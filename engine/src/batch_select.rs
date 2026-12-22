use crate::gpu_engine::GpuShape;

#[derive(Debug, Clone, Copy)]
pub struct BatchPolicy {
    pub rel_delta_threshold: f32,
    pub max_area_fraction: f32,
    pub hill_climb_pad: i32,
}

impl Default for BatchPolicy {
    fn default() -> Self {
        Self {
            rel_delta_threshold: 0.65,
            max_area_fraction: 0.08,
            hill_climb_pad: 48,
        }
    }
}

pub fn resolve_post_hc_overlaps(picked: &mut Vec<GpuShape>) {
    if picked.len() <= 1 {
        return;
    }
    picked.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));
    let mut kept: Vec<GpuShape> = Vec::with_capacity(picked.len());
    for sh in picked.iter().copied() {
        let pad = 2;
        let ax0 = sh.bx0 - pad;
        let ay0 = sh.by0 - pad;
        let ax1 = sh.bx1 + pad;
        let ay1 = sh.by1 + pad;
        let overlaps = kept.iter().any(|k| {
            !(ax1 < k.bx0 - pad || k.bx1 + pad < ax0 || ay1 < k.by0 - pad || k.by1 + pad < ay0)
        });
        if !overlaps {
            kept.push(sh);
        }
    }
    *picked = kept;
}

pub fn adaptive_pad(sh: &GpuShape, max_pad: i32) -> i32 {
    let bw = (sh.bx1 - sh.bx0 + 1).max(1);
    let bh = (sh.by1 - sh.by0 + 1).max(1);
    (bw.max(bh) / 2).clamp(16, max_pad.max(16))
}

pub fn effective_batch_limit(
    requested_batch_k: usize,
    cur_layer: u32,
    stop_at: u32,
    next_checkpoint: Option<u32>,
) -> usize {
    let remaining = stop_at.saturating_sub(cur_layer) as usize;
    if remaining <= 1 {
        return remaining;
    }
    let milestone_cap = match next_checkpoint {
        Some(cp) if cp > cur_layer => (cp - cur_layer) as usize,
        _ => remaining,
    };
    let cap = remaining.min(milestone_cap).max(1);

    if requested_batch_k == 1 {
        return 1;
    }
    let target_k = if requested_batch_k == 0 { 12 } else { requested_batch_k };
    let warmup = (stop_at / 16).clamp(20, 60);
    if cur_layer < warmup {
        return 1;
    }
    let progress = ((cur_layer - warmup) as f32) / ((stop_at.saturating_sub(warmup)).max(1) as f32);
    let ramped = (2.0 + progress * ((target_k.saturating_sub(2)) as f32)).round() as usize;
    ramped.clamp(1, target_k).min(cap)
}

pub fn select_disjoint_batch(
    candidates: &[GpuShape],
    limit_k: usize,
    img_w: u32,
    img_h: u32,
    policy: BatchPolicy,
) -> Vec<GpuShape> {
    if limit_k == 0 {
        return Vec::new();
    }

    let mut valid: Vec<GpuShape> = candidates
        .iter()
        .copied()
        .filter(|s| s.a > 0 && s.delta.is_finite() && s.delta < 0.0)
        .collect();
    if valid.is_empty() {
        return Vec::new();
    }

    valid.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));
    let best = valid[0];
    if limit_k == 1 {
        return vec![best];
    }

    let canvas_area = (img_w as f32) * (img_h as f32);
    let best_area = ((best.bx1 - best.bx0 + 1).max(1) as f32) * ((best.by1 - best.by0 + 1).max(1) as f32);
    if best_area > policy.max_area_fraction * canvas_area {
        return vec![best];
    }

    let delta_cutoff = best.delta * policy.rel_delta_threshold;
    let max_pad = policy.hill_climb_pad;
    let mut picked: Vec<GpuShape> = Vec::with_capacity(limit_k);
    let mut padded_boxes: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(limit_k);

    for cand in valid {
        if picked.len() >= limit_k {
            break;
        }
        if cand.delta > delta_cutoff {
            // Sorted ascending (most negative first), so subsequent ones are also worse.
            break;
        }
        let area = ((cand.bx1 - cand.bx0 + 1).max(1) as f32) * ((cand.by1 - cand.by0 + 1).max(1) as f32);
        if area > policy.max_area_fraction * canvas_area {
            continue;
        }
        let pad = adaptive_pad(&cand, max_pad);
        let ax0 = cand.bx0 - pad;
        let ay0 = cand.by0 - pad;
        let ax1 = cand.bx1 + pad;
        let ay1 = cand.by1 + pad;

        let overlaps = padded_boxes.iter().any(|&(bx0, by0, bx1, by1)| {
            !(ax1 < bx0 || bx1 < ax0 || ay1 < by0 || by1 < ay0)
        });
        if !overlaps {
            picked.push(cand);
            padded_boxes.push((ax0, ay0, ax1, ay1));
        }
    }

    if picked.is_empty() {
        picked.push(best);
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_shape(x0: i32, y0: i32, x1: i32, y1: i32, delta: f32) -> GpuShape {
        GpuShape {
            x: ((x0 + x1) / 2) as f32,
            y: ((y0 + y1) / 2) as f32,
            w: ((x1 - x0) / 2) as f32,
            h: ((y1 - y0) / 2) as f32,
            rot_deg: 0.0,
            shape_type: 16,
            r: 255,
            g: 255,
            b: 255,
            a: 255,
            delta,
            bx0: x0,
            by0: y0,
            bx1: x1,
            by1: y1,
            skew: 0.0,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        }
    }

    #[test]
    fn selects_non_overlapping_within_threshold() {
        let cands = vec![
            mk_shape(10, 10, 50, 50, -100.0),
            mk_shape(20, 20, 60, 60, -95.0),   // overlaps #1
            mk_shape(200, 200, 240, 240, -70.0), // disjoint, passes -65 cutoff
            mk_shape(400, 400, 440, 440, -20.0), // fails -65 cutoff
        ];
        let picked = select_disjoint_batch(&cands, 8, 1000, 1000, BatchPolicy::default());
        assert_eq!(picked.len(), 2);
        assert_eq!(picked[0].delta, -100.0);
        assert_eq!(picked[1].delta, -70.0);
    }

    #[test]
    fn caps_batch_at_save_at_milestone() {
        assert_eq!(effective_batch_limit(0, 497, 1000, Some(500)), 3);
        assert_eq!(effective_batch_limit(1, 500, 1000, Some(1000)), 1);
    }

    #[test]
    fn adaptive_pad_scales_with_shape_span() {
        let small = mk_shape(10, 10, 20, 20, -10.0);
        assert_eq!(adaptive_pad(&small, 48), 16);
        let medium = mk_shape(10, 10, 69, 39, -10.0);
        assert_eq!(adaptive_pad(&medium, 48), 30);
        let large = mk_shape(0, 0, 200, 200, -10.0);
        assert_eq!(adaptive_pad(&large, 48), 48);
    }
}
