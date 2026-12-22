use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct QualityMetrics {
    pub rmse: f64,
    pub psnr: f64,
    pub delta_e: f64,
    pub edge_psnr: f64,
    pub edge_delta_e: f64,
}

fn srgb_to_linear_lut() -> [f64; 256] {
    let mut lut = [0.0f64; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let c = (i as f64) / 255.0;
        *slot = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
    }
    lut
}

#[inline]
fn lab_f(t: f64) -> f64 {
    if t > 0.008856 {
        t.cbrt()
    } else {
        7.787 * t + (16.0 / 116.0)
    }
}

#[inline]
fn rgb_to_lab(r: u8, g: u8, b: u8, lut: &[f64; 256]) -> (f64, f64, f64) {
    let rl = lut[r as usize];
    let gl = lut[g as usize];
    let bl = lut[b as usize];

    let x = (0.412453 * rl + 0.357580 * gl + 0.180423 * bl) / 0.950456;
    let y = 0.212671 * rl + 0.715160 * gl + 0.072169 * bl;
    let z = (0.019334 * rl + 0.119193 * gl + 0.950227 * bl) / 1.088754;

    let fx = lab_f(x);
    let fy = lab_f(y);
    let fz = lab_f(z);

    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy);
    let bb = 200.0 * (fy - fz);
    (l, a, bb)
}

#[inline]
fn reflect_101(idx: isize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let mut i = idx;
    let max_i = (len - 1) as isize;
    while i < 0 || i > max_i {
        if i < 0 {
            i = -i;
        }
        if i > max_i {
            i = 2 * max_i - i;
        }
    }
    i as usize
}

pub fn compute_quality_metrics(
    target_rgba: &[u8],
    rendered_rgba: &[u8],
    width: u32,
    height: u32,
) -> QualityMetrics {
    let w = width as usize;
    let h = height as usize;
    let total = w.checked_mul(h).unwrap_or(0);
    let needed = total.checked_mul(4).unwrap_or(usize::MAX);
    if total == 0 || target_rgba.len() < needed || rendered_rgba.len() < needed {
        return QualityMetrics {
            rmse: 0.0,
            psnr: 100.0,
            delta_e: 0.0,
            edge_psnr: 100.0,
            edge_delta_e: 0.0,
        };
    }

    let lut = srgb_to_linear_lut();
    let mut opaque_count = 0usize;
    let mut sq_err_sum = 0.0f64;
    let mut de_sum = 0.0f64;

    let mut gray = vec![0.0f32; total];
    let mut de_map = vec![0.0f64; total];
    let mut sq_map = vec![0.0f64; total];

    for i in 0..total {
        let base = i * 4;
        let tr = target_rgba[base];
        let tg = target_rgba[base + 1];
        let tb = target_rgba[base + 2];
        let ta = target_rgba[base + 3];

        gray[i] = (0.299 * (tr as f32) + 0.587 * (tg as f32) + 0.114 * (tb as f32)).round();

        if ta == 0 {
            continue;
        }

        let rr = rendered_rgba[base];
        let rg = rendered_rgba[base + 1];
        let rb = rendered_rgba[base + 2];

        let dr = (rr as f64) - (tr as f64);
        let dg = (rg as f64) - (tg as f64);
        let db = (rb as f64) - (tb as f64);
        let sq = dr * dr + dg * dg + db * db;
        sq_map[i] = sq;
        sq_err_sum += sq;

        let (tl, ta_lab, tb_lab) = rgb_to_lab(tr, tg, tb, &lut);
        let (rl, ra_lab, rb_lab) = rgb_to_lab(rr, rg, rb, &lut);
        let dl = rl - tl;
        let da = ra_lab - ta_lab;
        let dbb = rb_lab - tb_lab;
        let de = (dl * dl + da * da + dbb * dbb).sqrt();
        de_map[i] = de;
        de_sum += de;
        opaque_count += 1;
    }

    if opaque_count == 0 {
        return QualityMetrics {
            rmse: 0.0,
            psnr: 100.0,
            delta_e: 0.0,
            edge_psnr: 100.0,
            edge_delta_e: 0.0,
        };
    }

    let mse = sq_err_sum / (3.0 * (opaque_count as f64));
    let rmse = mse.sqrt();
    let psnr = if mse <= 1e-12 {
        100.0
    } else {
        20.0 * (255.0 / rmse).log10()
    };
    let delta_e = de_sum / (opaque_count as f64);

    let mut gmag = vec![0.0f32; total];
    let mut opaque_gmags = Vec::with_capacity(opaque_count);

    for y in 0..h {
        let ym1 = reflect_101(y as isize - 1, h);
        let y0 = y;
        let yp1 = reflect_101(y as isize + 1, h);
        for x in 0..w {
            let xm1 = reflect_101(x as isize - 1, w);
            let x0 = x;
            let xp1 = reflect_101(x as isize + 1, w);

            let p00 = gray[ym1 * w + xm1];
            let p10 = gray[ym1 * w + x0];
            let p20 = gray[ym1 * w + xp1];
            let p01 = gray[y0 * w + xm1];
            let p21 = gray[y0 * w + xp1];
            let p02 = gray[yp1 * w + xm1];
            let p12 = gray[yp1 * w + x0];
            let p22 = gray[yp1 * w + xp1];

            let gx = (p20 - p00) + 2.0 * (p21 - p01) + (p22 - p02);
            let gy = (p02 - p00) + 2.0 * (p12 - p10) + (p22 - p20);
            let mag = (gx * gx + gy * gy).sqrt();
            let idx = y * w + x;
            gmag[idx] = mag;
            if target_rgba[idx * 4 + 3] > 0 {
                opaque_gmags.push(mag);
            }
        }
    }

    let pos = 0.80 * ((opaque_gmags.len() - 1) as f64);
    let lo_idx = pos.floor() as usize;
    let hi_idx = pos.ceil() as usize;
    let frac = (pos - (lo_idx as f64)) as f32;
    opaque_gmags.select_nth_unstable_by(lo_idx, |a, b| a.total_cmp(b));
    let lo_val = opaque_gmags[lo_idx];
    let thresh = if hi_idx == lo_idx {
        lo_val
    } else {
        let hi_val = *opaque_gmags[lo_idx + 1..]
            .iter()
            .min_by(|a, b| a.total_cmp(b))
            .unwrap_or(&lo_val);
        lo_val + frac * (hi_val - lo_val)
    };

    let mut edge_count = 0usize;
    let mut edge_sq_sum = 0.0f64;
    let mut edge_de_sum = 0.0f64;
    for i in 0..total {
        if target_rgba[i * 4 + 3] > 0 && gmag[i] >= thresh {
            edge_sq_sum += sq_map[i];
            edge_de_sum += de_map[i];
            edge_count += 1;
        }
    }

    let (edge_psnr, edge_delta_e) = if edge_count > 0 {
        let emse = edge_sq_sum / (3.0 * (edge_count as f64));
        let epsnr = if emse <= 1e-12 {
            100.0
        } else {
            20.0 * (255.0 / emse.sqrt()).log10()
        };
        (epsnr, edge_de_sum / (edge_count as f64))
    } else {
        (psnr, delta_e)
    };

    QualityMetrics {
        rmse,
        psnr,
        delta_e,
        edge_psnr,
        edge_delta_e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_images_give_perfect_metrics() {
        let img = vec![120, 80, 200, 255, 40, 190, 10, 255, 255, 255, 255, 255, 0, 0, 0, 255];
        let m = compute_quality_metrics(&img, &img, 2, 2);
        assert_eq!(m.rmse, 0.0);
        assert_eq!(m.psnr, 100.0);
        assert!(m.delta_e.abs() < 1e-12);
        assert_eq!(m.edge_psnr, 100.0);
    }

    #[test]
    fn uniform_offset_gives_exact_rmse_and_psnr() {
        let target = vec![100, 100, 100, 255, 100, 100, 100, 255, 100, 100, 100, 255, 100, 100, 100, 255];
        let rendered = vec![110, 110, 110, 255, 110, 110, 110, 255, 110, 110, 110, 255, 110, 110, 110, 255];
        let m = compute_quality_metrics(&target, &rendered, 2, 2);
        assert!((m.rmse - 10.0).abs() < 1e-9);
        let expected_psnr = 20.0 * (255.0f64 / 10.0).log10();
        assert!((m.psnr - expected_psnr).abs() < 1e-9);
        assert!(m.delta_e > 0.0);
    }

    #[test]
    fn fully_transparent_target_returns_default_perfect() {
        let target = vec![0u8; 16];
        let rendered = vec![255u8; 16];
        let m = compute_quality_metrics(&target, &rendered, 2, 2);
        assert_eq!(m.rmse, 0.0);
        assert_eq!(m.psnr, 100.0);
        assert_eq!(m.delta_e, 0.0);
    }
}
