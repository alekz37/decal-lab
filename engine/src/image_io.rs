use crate::json_io::replace_file_with_retry;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageBuffer, Rgba, RgbaImage};
use std::fs;
use std::path::Path;

pub const ALPHA_OPAQUE_THRESHOLD: u8 = 128;
const PARALLEL_PIXEL_THRESHOLD: usize = 262_144;

fn parallel_worker_count(total_pixels: usize) -> usize {
    if total_pixels < PARALLEL_PIXEL_THRESHOLD {
        return 1;
    }
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(16)
}

pub struct LoadedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub has_transparency: bool,
    pub background_color: [u8; 4],
}

fn bleed_rgb_from_alpha_threshold(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    passes: usize,
    alpha_threshold: u8,
) {
    let w = width as usize;
    let h = height as usize;
    let Some(total) = w.checked_mul(h) else {
        return;
    };
    let Some(needed) = total.checked_mul(4) else {
        return;
    };
    if total == 0 || rgba.len() < needed {
        return;
    }
    let mut known = vec![false; total];
    let mut any_known = false;
    for (i, px) in rgba[..total * 4].chunks_exact(4).enumerate() {
        if px[3] >= alpha_threshold {
            known[i] = true;
            any_known = true;
        }
    }
    if !any_known {
        return;
    }
    let unlimited = passes == 0 || passes == usize::MAX;
    let workers = parallel_worker_count(total);
    let mut frontier = Vec::new();
    let rgba_ro: &[u8] = &rgba[..total * 4];
    let updates: Vec<(usize, u8, u8, u8)> = if workers <= 1 {
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if known[idx] {
                    continue;
                }
                let mut sr: u32 = 0;
                let mut sg: u32 = 0;
                let mut sb: u32 = 0;
                let mut cnt: u32 = 0;
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let ni = ny * w + nx;
                        if known[ni] {
                            sr += rgba_ro[ni * 4] as u32;
                            sg += rgba_ro[ni * 4 + 1] as u32;
                            sb += rgba_ro[ni * 4 + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    out.push((idx, (sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8));
                }
            }
        }
        out
    } else {
        let rows_per_band = h.div_ceil(workers).max(1);
        let known_ref = &known;
        std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(workers);
            for band_idx in 0..workers {
                let y0 = band_idx * rows_per_band;
                if y0 >= h {
                    break;
                }
                let y1 = (y0 + rows_per_band).min(h);
                handles.push(s.spawn(move || {
                    let mut out = Vec::new();
                    for y in y0..y1 {
                        for x in 0..w {
                            let idx = y * w + x;
                            if known_ref[idx] {
                                continue;
                            }
                            let mut sr: u32 = 0;
                            let mut sg: u32 = 0;
                            let mut sb: u32 = 0;
                            let mut cnt: u32 = 0;
                            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                                    let ni = ny * w + nx;
                                    if known_ref[ni] {
                                        sr += rgba_ro[ni * 4] as u32;
                                        sg += rgba_ro[ni * 4 + 1] as u32;
                                        sb += rgba_ro[ni * 4 + 2] as u32;
                                        cnt += 1;
                                    }
                                }
                            }
                            if cnt > 0 {
                                out.push((idx, (sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8));
                            }
                        }
                    }
                    out
                }));
            }
            let mut merged = Vec::new();
            for handle in handles {
                if let Ok(part) = handle.join() {
                    merged.extend(part);
                }
            }
            merged
        })
    };
    for (idx, r, g, b) in updates {
        rgba[idx * 4] = r;
        rgba[idx * 4 + 1] = g;
        rgba[idx * 4 + 2] = b;
        known[idx] = true;
        frontier.push(idx);
    }
    let mut depth = 1usize;
    if frontier.is_empty() || (!unlimited && depth >= passes) {
        return;
    }
    let mut sums = vec![[0u32; 3]; total];
    let mut counts = vec![0u8; total];
    while !frontier.is_empty() && (unlimited || depth < passes) {
        let mut candidates = Vec::new();
        for &idx in &frontier {
            let x = idx % w;
            let y = idx / w;
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let ni = ny * w + nx;
                    if !known[ni] {
                        if counts[ni] == 0 {
                            candidates.push(ni);
                        }
                        sums[ni][0] += rgba[idx * 4] as u32;
                        sums[ni][1] += rgba[idx * 4 + 1] as u32;
                        sums[ni][2] += rgba[idx * 4 + 2] as u32;
                        counts[ni] += 1;
                    }
                }
            }
        }
        for &idx in &candidates {
            let count = counts[idx] as u32;
            if count > 0 {
                rgba[idx * 4] = (sums[idx][0] / count) as u8;
                rgba[idx * 4 + 1] = (sums[idx][1] / count) as u8;
                rgba[idx * 4 + 2] = (sums[idx][2] / count) as u8;
                known[idx] = true;
            }
            sums[idx] = [0; 3];
            counts[idx] = 0;
        }
        frontier = candidates;
        depth += 1;
    }
}

pub fn bleed_transparent_rgb(rgba: &mut [u8], width: u32, height: u32, passes: usize) {
    bleed_rgb_from_alpha_threshold(rgba, width, height, passes, ALPHA_OPAQUE_THRESHOLD);
}

pub fn decontaminate_alpha_rim(rgba: &mut [u8], width: u32, height: u32, passes: usize) {
    bleed_rgb_from_alpha_threshold(rgba, width, height, passes, 250);
}

pub fn clamp_opaque_rim_overshoot(rgba: &mut [u8], width: u32, height: u32) {
    let w = width as usize;
    let h = height as usize;
    if w < 3 || h < 3 || rgba.len() < w * h * 4 {
        return;
    }
    let total = w * h;
    let orig = rgba[..total * 4].to_vec();
    let mut is_rim = vec![false; total];
    let workers = parallel_worker_count(total);
    let rows_per_band = h.div_ceil(workers).max(1);

    if workers <= 1 {
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if orig[idx * 4 + 3] < ALPHA_OPAQUE_THRESHOLD {
                    continue;
                }
                'nbr: for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        if orig[(ny * w + nx) * 4 + 3] < ALPHA_OPAQUE_THRESHOLD {
                            is_rim[idx] = true;
                            break 'nbr;
                        }
                    }
                }
            }
        }
    } else {
        let orig_ref = &orig;
        std::thread::scope(|s| {
            for (band_idx, rim_band) in is_rim.chunks_mut(rows_per_band * w).enumerate() {
                let y_start = band_idx * rows_per_band;
                let band_h = rim_band.len() / w;
                s.spawn(move || {
                    for ly in 0..band_h {
                        let y = y_start + ly;
                        for x in 0..w {
                            let idx = y * w + x;
                            if orig_ref[idx * 4 + 3] < ALPHA_OPAQUE_THRESHOLD {
                                continue;
                            }
                            'nbr: for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                                    if orig_ref[(ny * w + nx) * 4 + 3] < ALPHA_OPAQUE_THRESHOLD {
                                        rim_band[ly * w + x] = true;
                                        break 'nbr;
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
    }

    if workers <= 1 {
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if !is_rim[idx] {
                    continue;
                }
                let mut sr: u32 = 0;
                let mut sg: u32 = 0;
                let mut sb: u32 = 0;
                let mut cnt: u32 = 0;
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let ni = ny * w + nx;
                        if !is_rim[ni] && orig[ni * 4 + 3] >= 250 {
                            sr += orig[ni * 4] as u32;
                            sg += orig[ni * 4 + 1] as u32;
                            sb += orig[ni * 4 + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt >= 1 {
                    let ar = (sr / cnt) as i32;
                    let ag = (sg / cnt) as i32;
                    let ab = (sb / cnt) as i32;
                    let dr = (orig[idx * 4] as i32 - ar).abs();
                    let dg = (orig[idx * 4 + 1] as i32 - ag).abs();
                    let db = (orig[idx * 4 + 2] as i32 - ab).abs();
                    if dr.max(dg).max(db) <= 32 {
                        rgba[idx * 4] = ar as u8;
                        rgba[idx * 4 + 1] = ag as u8;
                        rgba[idx * 4 + 2] = ab as u8;
                    }
                }
            }
        }
    } else {
        let orig_ref = &orig;
        let is_rim_ref = &is_rim;
        std::thread::scope(|s| {
            for (band_idx, rgba_band) in
                rgba[..total * 4].chunks_mut(rows_per_band * w * 4).enumerate()
            {
                let y_start = band_idx * rows_per_band;
                let band_h = rgba_band.len() / (w * 4);
                s.spawn(move || {
                    for ly in 0..band_h {
                        let y = y_start + ly;
                        for x in 0..w {
                            let idx = y * w + x;
                            if !is_rim_ref[idx] {
                                continue;
                            }
                            let mut sr: u32 = 0;
                            let mut sg: u32 = 0;
                            let mut sb: u32 = 0;
                            let mut cnt: u32 = 0;
                            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                                    let ni = ny * w + nx;
                                    if !is_rim_ref[ni] && orig_ref[ni * 4 + 3] >= 250 {
                                        sr += orig_ref[ni * 4] as u32;
                                        sg += orig_ref[ni * 4 + 1] as u32;
                                        sb += orig_ref[ni * 4 + 2] as u32;
                                        cnt += 1;
                                    }
                                }
                            }
                            if cnt >= 1 {
                                let ar = (sr / cnt) as i32;
                                let ag = (sg / cnt) as i32;
                                let ab = (sb / cnt) as i32;
                                let dr = (orig_ref[idx * 4] as i32 - ar).abs();
                                let dg = (orig_ref[idx * 4 + 1] as i32 - ag).abs();
                                let db = (orig_ref[idx * 4 + 2] as i32 - ab).abs();
                                if dr.max(dg).max(db) <= 32 {
                                    let off = (ly * w + x) * 4;
                                    rgba_band[off] = ar as u8;
                                    rgba_band[off + 1] = ag as u8;
                                    rgba_band[off + 2] = ab as u8;
                                }
                            }
                        }
                    }
                });
            }
        });
    }
}

fn heal_isolated_alpha_pinholes(rgba: &mut [u8], width: u32, height: u32) {
    let w = width as usize;
    let h = height as usize;
    if w < 3 || h < 3 || rgba.len() < w * h * 4 {
        return;
    }
    let orig_a: Vec<u8> = rgba[..w * h * 4].chunks_exact(4).map(|px| px[3]).collect();
    let workers = parallel_worker_count(w * h);
    if workers <= 1 {
        for y in 1..(h - 1) {
            for x in 1..(w - 1) {
                let idx = y * w + x;
                let a = orig_a[idx];
                if (96..ALPHA_OPAQUE_THRESHOLD).contains(&a) {
                    let opaque_neighbors = (orig_a[idx - 1] >= ALPHA_OPAQUE_THRESHOLD) as u8
                        + (orig_a[idx + 1] >= ALPHA_OPAQUE_THRESHOLD) as u8
                        + (orig_a[idx - w] >= ALPHA_OPAQUE_THRESHOLD) as u8
                        + (orig_a[idx + w] >= ALPHA_OPAQUE_THRESHOLD) as u8;
                    if opaque_neighbors >= 3 {
                        rgba[idx * 4 + 3] = ALPHA_OPAQUE_THRESHOLD;
                    }
                }
            }
        }
    } else {
        let interior_rows = h - 2;
        let rows_per_band = interior_rows.div_ceil(workers).max(1);
        let orig_a_ref = &orig_a;
        std::thread::scope(|s| {
            for (band_idx, band) in rgba[w * 4..(h - 1) * w * 4]
                .chunks_mut(rows_per_band * w * 4)
                .enumerate()
            {
                let y_start = 1 + band_idx * rows_per_band;
                let band_h = band.len() / (w * 4);
                s.spawn(move || {
                    for ly in 0..band_h {
                        let y = y_start + ly;
                        for x in 1..(w - 1) {
                            let idx = y * w + x;
                            let a = orig_a_ref[idx];
                            if (96..ALPHA_OPAQUE_THRESHOLD).contains(&a) {
                                let opaque_neighbors =
                                    (orig_a_ref[idx - 1] >= ALPHA_OPAQUE_THRESHOLD) as u8
                                        + (orig_a_ref[idx + 1] >= ALPHA_OPAQUE_THRESHOLD) as u8
                                        + (orig_a_ref[idx - w] >= ALPHA_OPAQUE_THRESHOLD) as u8
                                        + (orig_a_ref[idx + w] >= ALPHA_OPAQUE_THRESHOLD) as u8;
                                if opaque_neighbors >= 3 {
                                    band[(ly * w + x) * 4 + 3] = ALPHA_OPAQUE_THRESHOLD;
                                }
                            }
                        }
                    }
                });
            }
        });
    }
}

pub fn unpremultiply_if_black_matted(rgba: &mut [u8]) -> bool {
    let total_px = rgba.len() / 4;
    let workers = parallel_worker_count(total_px);
    let mut semi_cnt: u64 = 0;
    let mut le_alpha_cnt: u64 = 0;
    let mut solid_cnt: u64 = 0;
    let mut solid_max_sum: u64 = 0;

    if workers <= 1 {
        for px in rgba.chunks_exact(4) {
            let a = px[3];
            let max_c = px[0].max(px[1]).max(px[2]);
            if (1..=220).contains(&a) {
                semi_cnt += 1;
                if max_c <= a.saturating_add(16) {
                    le_alpha_cnt += 1;
                }
            } else if a >= 250 {
                solid_cnt += 1;
                solid_max_sum += max_c as u64;
            }
        }
    } else {
        let px_per_chunk = total_px.div_ceil(workers).max(1);
        let counts = std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(workers);
            for chunk in rgba[..total_px * 4].chunks(px_per_chunk * 4) {
                handles.push(s.spawn(move || {
                    let mut sc: u64 = 0;
                    let mut lc: u64 = 0;
                    let mut oc: u64 = 0;
                    let mut om: u64 = 0;
                    for px in chunk.chunks_exact(4) {
                        let a = px[3];
                        let max_c = px[0].max(px[1]).max(px[2]);
                        if (1..=220).contains(&a) {
                            sc += 1;
                            if max_c <= a.saturating_add(16) {
                                lc += 1;
                            }
                        } else if a >= 250 {
                            oc += 1;
                            om += max_c as u64;
                        }
                    }
                    (sc, lc, oc, om)
                }));
            }
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect::<Vec<_>>()
        });
        for (sc, lc, oc, om) in counts {
            semi_cnt += sc;
            le_alpha_cnt += lc;
            solid_cnt += oc;
            solid_max_sum += om;
        }
    }

    if semi_cnt >= 16
        && solid_cnt >= 16
        && (solid_max_sum / solid_cnt) >= 80
        && le_alpha_cnt.saturating_mul(100) >= semi_cnt.saturating_mul(95)
    {
        if workers <= 1 {
            for px in rgba.chunks_exact_mut(4) {
                let a = px[3];
                if (1..250).contains(&a) {
                    let scale = 255.0f32 / (a as f32);
                    px[0] = ((px[0] as f32) * scale).round().clamp(0.0, 255.0) as u8;
                    px[1] = ((px[1] as f32) * scale).round().clamp(0.0, 255.0) as u8;
                    px[2] = ((px[2] as f32) * scale).round().clamp(0.0, 255.0) as u8;
                }
            }
        } else {
            let px_per_chunk = total_px.div_ceil(workers).max(1);
            std::thread::scope(|s| {
                for chunk in rgba[..total_px * 4].chunks_mut(px_per_chunk * 4) {
                    s.spawn(move || {
                        for px in chunk.chunks_exact_mut(4) {
                            let a = px[3];
                            if (1..250).contains(&a) {
                                let scale = 255.0f32 / (a as f32);
                                px[0] = ((px[0] as f32) * scale).round().clamp(0.0, 255.0) as u8;
                                px[1] = ((px[1] as f32) * scale).round().clamp(0.0, 255.0) as u8;
                                px[2] = ((px[2] as f32) * scale).round().clamp(0.0, 255.0) as u8;
                            }
                        }
                    });
                }
            });
        }
        return true;
    }
    false
}

pub fn compute_outside_distance_field(
    rgba: &[u8],
    width: u32,
    height: u32,
    has_transparency: bool,
) -> Vec<f32> {
    let w = width as usize;
    let h = height as usize;
    let total = w * h;
    if !has_transparency || w == 0 || h == 0 || rgba.len() < total * 4 {
        return vec![0.0f32; total];
    }

    let mut dist = vec![1.0e6f32; total];
    for (i, px) in rgba.chunks_exact(4).enumerate() {
        if px[3] >= ALPHA_OPAQUE_THRESHOLD {
            dist[i] = 0.0;
        }
    }

    const DIAG: f32 = std::f32::consts::SQRT_2;

    // Forward pass (top-left to bottom-right)
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let mut d = dist[idx];
            if d <= 0.0 {
                continue;
            }
            if x > 0 {
                d = d.min(dist[idx - 1] + 1.0);
            }
            if y > 0 {
                let up = (y - 1) * w + x;
                d = d.min(dist[up] + 1.0);
                if x > 0 {
                    d = d.min(dist[up - 1] + DIAG);
                }
                if x + 1 < w {
                    d = d.min(dist[up + 1] + DIAG);
                }
            }
            dist[idx] = d;
        }
    }

    // Backward pass (bottom-right to top-left)
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let idx = y * w + x;
            let mut d = dist[idx];
            if d <= 0.0 {
                continue;
            }
            if x + 1 < w {
                d = d.min(dist[idx + 1] + 1.0);
            }
            if y + 1 < h {
                let dn = (y + 1) * w + x;
                d = d.min(dist[dn] + 1.0);
                if x > 0 {
                    d = d.min(dist[dn - 1] + DIAG);
                }
                if x + 1 < w {
                    d = d.min(dist[dn + 1] + DIAG);
                }
            }
            dist[idx] = d.min(32.0);
        }
    }

    for d in &mut dist {
        *d = d.clamp(0.0, 32.0);
    }
    dist
}

#[allow(dead_code)]
pub fn load_target_image(
    path: &Path,
    max_resolution: u32,
    allow_upscale: bool,
) -> Result<LoadedImage, String> {
    load_target_image_with_dims(path, max_resolution, allow_upscale, None)
}

pub fn load_target_image_with_dims(
    path: &Path,
    max_resolution: u32,
    allow_upscale: bool,
    forced_dims: Option<(u32, u32)>,
) -> Result<LoadedImage, String> {
    let img =
        image::open(path).map_err(|e| format!("failed to open image {}: {e}", path.display()))?;
    let (orig_w, orig_h) = img.dimensions();
    let max_dim = orig_w.max(orig_h);

    let (target_w, target_h, filter) =
        if let Some((fw, fh)) = forced_dims.filter(|&(w, h)| w > 0 && h > 0) {
            if (orig_w, orig_h) == (fw, fh) {
                (orig_w, orig_h, None)
            } else if fw > orig_w || fh > orig_h {
                (fw, fh, Some(FilterType::CatmullRom))
            } else {
                (fw, fh, Some(FilterType::Lanczos3))
            }
        } else if max_resolution > 0 && max_dim > max_resolution {
            let ratio = max_resolution as f64 / max_dim as f64;
            let new_w = ((orig_w as f64 * ratio).round() as u32).max(1);
            let new_h = ((orig_h as f64 * ratio).round() as u32).max(1);
            (new_w, new_h, Some(FilterType::Lanczos3))
        } else if allow_upscale {
            let min_target = if max_resolution > 0 {
                max_resolution.min(768)
            } else {
                768
            };
            if max_dim > 0 && max_dim < min_target {
                let ratio = min_target as f64 / max_dim as f64;
                let new_w = ((orig_w as f64 * ratio).round() as u32).max(1);
                let new_h = ((orig_h as f64 * ratio).round() as u32).max(1);
                (new_w, new_h, Some(FilterType::CatmullRom))
            } else {
                (orig_w, orig_h, None)
            }
        } else {
            (orig_w, orig_h, None)
        };

    let mut raw_rgba = img.to_rgba8();
    let raw_has_transparency = raw_rgba.pixels().any(|p| p[3] < 255);

    let rgba_img: RgbaImage = if raw_has_transparency {
        let black_matted = unpremultiply_if_black_matted(raw_rgba.as_mut());
        if black_matted {
            decontaminate_alpha_rim(raw_rgba.as_mut(), orig_w, orig_h, 4);
        }
        clamp_opaque_rim_overshoot(raw_rgba.as_mut(), orig_w, orig_h);
        if filter.is_some() {
            let scale = (orig_w.max(orig_h) as f64) / (target_w.max(target_h).max(1) as f64);
            let pre_passes = ((scale * 3.0).ceil() as usize + 2).clamp(8, 32);
            bleed_transparent_rgb(raw_rgba.as_mut(), orig_w, orig_h, pre_passes);
            let mut out = DynamicImage::ImageRgba8(raw_rgba)
                .resize_exact(target_w, target_h, FilterType::Triangle)
                .to_rgba8();
            heal_isolated_alpha_pinholes(out.as_mut(), target_w, target_h);
            clamp_opaque_rim_overshoot(out.as_mut(), target_w, target_h);
            bleed_transparent_rgb(out.as_mut(), target_w, target_h, 4);
            out
        } else {
            bleed_transparent_rgb(raw_rgba.as_mut(), orig_w, orig_h, 8);
            raw_rgba
        }
    } else if let Some(filter_type) = filter {
        DynamicImage::ImageRgba8(raw_rgba)
            .resize_exact(target_w, target_h, filter_type)
            .to_rgba8()
    } else {
        raw_rgba
    };

    let (width, height) = rgba_img.dimensions();
    let rgba = rgba_img.into_raw();

    let mut has_transparency = false;
    let mut sum_r: u64 = 0;
    let mut sum_g: u64 = 0;
    let mut sum_b: u64 = 0;
    let mut count: u64 = 0;

    let total_px = rgba.len() / 4;
    let workers = parallel_worker_count(total_px);
    if workers <= 1 {
        for px in rgba.chunks_exact(4) {
            if px[3] < 255 {
                has_transparency = true;
            }
            if px[3] > 0 {
                sum_r += px[0] as u64;
                sum_g += px[1] as u64;
                sum_b += px[2] as u64;
                count += 1;
            }
        }
    } else {
        let px_per_chunk = total_px.div_ceil(workers).max(1);
        let parts = std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(workers);
            for chunk in rgba[..total_px * 4].chunks(px_per_chunk * 4) {
                handles.push(s.spawn(move || {
                    let mut ht = false;
                    let mut sr: u64 = 0;
                    let mut sg: u64 = 0;
                    let mut sb: u64 = 0;
                    let mut cnt: u64 = 0;
                    for px in chunk.chunks_exact(4) {
                        if px[3] < 255 {
                            ht = true;
                        }
                        if px[3] > 0 {
                            sr += px[0] as u64;
                            sg += px[1] as u64;
                            sb += px[2] as u64;
                            cnt += 1;
                        }
                    }
                    (ht, sr, sg, sb, cnt)
                }));
            }
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect::<Vec<_>>()
        });
        for (ht, sr, sg, sb, cnt) in parts {
            has_transparency |= ht;
            sum_r += sr;
            sum_g += sg;
            sum_b += sb;
            count += cnt;
        }
    }

    let background_color = if has_transparency || count == 0 {
        [0, 0, 0, 0]
    } else {
        [
            (sum_r / count).min(255) as u8,
            (sum_g / count).min(255) as u8,
            (sum_b / count).min(255) as u8,
            255,
        ]
    };

    Ok(LoadedImage {
        width,
        height,
        rgba,
        has_transparency,
        background_color,
    })
}

pub fn load_subject_mask(path: &Path, width: u32, height: u32) -> Result<Vec<f32>, String> {
    if width == 0 || height == 0 {
        return Err("invalid target dimensions for subject mask".to_string());
    }
    let img = image::open(path)
        .map_err(|e| format!("failed to open subject mask {}: {e}", path.display()))?;
    let luma = img.to_luma8();
    let resized = if luma.dimensions() != (width, height) {
        DynamicImage::ImageLuma8(luma)
            .resize_exact(width, height, FilterType::Triangle)
            .to_luma8()
    } else {
        luma
    };
    Ok(resized
        .into_raw()
        .into_iter()
        .map(|v| ((v as f32) * (1.0f32 / 255.0f32)).clamp(0.0, 1.0))
        .collect())
}

pub fn save_preview_rgba_png(
    path: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create preview dir {}: {e}", parent.display()))?;
        }
    }

    let img: RgbaImage = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "invalid preview RGBA buffer size".to_string())?;

    let tmp_name = format!(
        "{}.{}.tmp.png",
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("preview"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    img.save_with_format(&tmp_path, image::ImageFormat::Png)
        .map_err(|e| format!("failed to write preview {}: {e}", tmp_path.display()))?;
    replace_file_with_retry(&tmp_path, path, 6, 20)
        .map_err(|e| format!("failed to rename preview {}: {e}", path.display()))
}

#[allow(dead_code)]
pub fn save_preview_png(
    path: &Path,
    width: u32,
    height: u32,
    canvas_rgb_f32: &[f32],
    target_rgba: &[u8],
    has_transparency: bool,
    max_preview_size: u32,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create preview dir {}: {e}", parent.display()))?;
        }
    }

    let mut out = vec![0u8; (width as usize) * (height as usize) * 4];
    for i in 0..(width as usize * height as usize) {
        let r = canvas_rgb_f32[i * 3].round().clamp(0.0, 255.0) as u8;
        let g = canvas_rgb_f32[i * 3 + 1].round().clamp(0.0, 255.0) as u8;
        let b = canvas_rgb_f32[i * 3 + 2].round().clamp(0.0, 255.0) as u8;
        let a = if has_transparency {
            target_rgba[i * 4 + 3]
        } else {
            255
        };
        out[i * 4] = r;
        out[i * 4 + 1] = g;
        out[i * 4 + 2] = b;
        out[i * 4 + 3] = a;
    }

    let img: RgbaImage = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, out)
        .ok_or_else(|| "invalid preview buffer size".to_string())?;
    let max_dim = width.max(height);
    let final_img = if max_preview_size > 0 && max_dim > max_preview_size {
        let ratio = max_preview_size as f64 / max_dim as f64;
        let pw = ((width as f64 * ratio).round() as u32).max(1);
        let ph = ((height as f64 * ratio).round() as u32).max(1);
        DynamicImage::ImageRgba8(img).resize_exact(pw, ph, FilterType::Triangle)
    } else {
        DynamicImage::ImageRgba8(img)
    };

    let tmp_name = format!(
        "{}.{}.tmp.png",
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("preview"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    final_img
        .save_with_format(&tmp_path, image::ImageFormat::Png)
        .map_err(|e| format!("failed to write preview {}: {e}", tmp_path.display()))?;
    replace_file_with_retry(&tmp_path, path, 6, 20)
        .map_err(|e| format!("failed to rename preview {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_preview_overwrites_succeed() {
        let dir = std::env::temp_dir().join("fp_turbo_preview_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("prev.png");
        let canvas = vec![128.0f32; 8 * 8 * 3];
        let rgba = vec![255u8; 8 * 8 * 4];
        for _ in 0..5 {
            save_preview_png(&p, 8, 8, &canvas, &rgba, false, 64).unwrap();
        }
        assert!(p.is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bleed_transparent_rgb_propagates_interior_color() {
        // 5x5 image with center pixel opaque red and transparent black surround
        let mut rgba = vec![0u8; 5 * 5 * 4];
        let center = (2 * 5 + 2) * 4;
        rgba[center] = 200;
        rgba[center + 1] = 40;
        rgba[center + 2] = 20;
        rgba[center + 3] = 255;

        bleed_transparent_rgb(&mut rgba, 5, 5, 2);

        // 1px neighbor should receive RGB (200, 40, 20) while keeping alpha = 0
        let n1 = (2 * 5 + 1) * 4;
        assert_eq!(rgba[n1], 200);
        assert_eq!(rgba[n1 + 1], 40);
        assert_eq!(rgba[n1 + 2], 20);
        assert_eq!(rgba[n1 + 3], 0);
        // 2px corner neighbor should also be filled on pass 2
        let n2 = 0;
        assert_eq!(rgba[n2], 200);
        assert_eq!(rgba[n2 + 3], 0);
    }

    #[test]
    fn bleed_transparent_rgb_reaches_pixels_beyond_four_pixels() {
        let mut rgba = vec![0u8; 17 * 17 * 4];
        let center = (8 * 17 + 8) * 4;
        rgba[center..center + 4].copy_from_slice(&[240, 30, 10, 255]);
        bleed_transparent_rgb(&mut rgba, 17, 17, usize::MAX);
        let distant = 0;
        assert_eq!(&rgba[distant..distant + 3], &[240, 30, 10]);
        assert_eq!(rgba[distant + 3], 0);
    }

    #[test]
    fn transparent_resize_keeps_red_edges_and_opaque_pixels_unchanged() {
        let dir = std::env::temp_dir().join("fp_turbo_alpha_resize_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("circle.png");
        let mut circle = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 0..32 {
            for x in 0..32 {
                let dx = x as f32 - 15.5;
                let dy = y as f32 - 15.5;
                if dx * dx + dy * dy <= 10.0 * 10.0 {
                    circle.put_pixel(x, y, Rgba([255, 0, 0, 255]));
                }
            }
        }
        circle.save(&p).unwrap();
        let resized = load_target_image_with_dims(&p, 0, false, Some((64, 64))).unwrap();
        assert!(
            resized
                .rgba
                .chunks_exact(4)
                .all(|px| px[3] == 0 || px[0] > 200),
            "bad edge: {:?}",
            resized
                .rgba
                .chunks_exact(4)
                .find(|px| px[3] > 0 && px[0] <= 200)
        );

        let opaque_path = dir.join("opaque.png");
        let opaque = RgbaImage::from_pixel(4, 3, Rgba([12, 34, 56, 255]));
        opaque.save(&opaque_path).unwrap();
        let loaded = load_target_image_with_dims(&opaque_path, 0, false, None).unwrap();
        assert_eq!(loaded.rgba, opaque.into_raw());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn transparent_downscale_lanczos3_avoids_dark_halos_and_ringing() {
        let dir = std::env::temp_dir().join("fp_turbo_downscale_alpha_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("circle_128.png");
        let mut circle = RgbaImage::from_pixel(128, 128, Rgba([0, 0, 0, 0]));
        for y in 0..128 {
            for x in 0..128 {
                let dx = x as f32 - 63.5;
                let dy = y as f32 - 63.5;
                if dx * dx + dy * dy <= 40.0 * 40.0 {
                    circle.put_pixel(x, y, Rgba([255, 0, 0, 255]));
                }
            }
        }
        circle.save(&p).unwrap();

        let resized = load_target_image_with_dims(&p, 0, false, Some((64, 64))).unwrap();
        assert!(resized.has_transparency);
        for px in resized.rgba.chunks_exact(4) {
            if px[3] >= ALPHA_OPAQUE_THRESHOLD {
                assert!(px[0] > 200, "dark/ringed red pixel on opaque/edge: {:?}", px);
                assert!(px[1] < 40 && px[2] < 40, "color ringing on edge: {:?}", px);
            }
        }
        let has_bled_transparent = resized
            .rgba
            .chunks_exact(4)
            .any(|px| px[3] == 0 && px[0] > 200);
        assert!(has_bled_transparent, "expected bled RGB near resized edge");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compute_outside_distance_field_measures_chamfer_distance() {
        let mut rgba = vec![0u8; 7 * 7 * 4];
        let c = (3 * 7 + 3) * 4;
        rgba[c + 3] = 255;

        let df = compute_outside_distance_field(&rgba, 7, 7, true);
        assert_eq!(df[3 * 7 + 3], 0.0);
        assert!((df[3 * 7 + 4] - 1.0).abs() < 1e-4);
        assert!((df[4 * 7 + 4] - std::f32::consts::SQRT_2).abs() < 1e-4);
        assert!((df[3 * 7 + 6] - 3.0).abs() < 1e-4);

        let opaque_df = compute_outside_distance_field(&rgba, 7, 7, false);
        assert!(opaque_df.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn load_target_image_respects_allow_upscale() {
        let dir = std::env::temp_dir().join("fp_turbo_upscale_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("small.png");
        let mut img = RgbaImage::new(200, 100);
        for y in 20..80 {
            for x in 40..160 {
                img.put_pixel(x, y, Rgba([220, 100, 50, 255]));
            }
        }
        img.save(&p).unwrap();

        let no_up = load_target_image(&p, 1024, false).unwrap();
        assert_eq!((no_up.width, no_up.height), (200, 100));

        let with_up = load_target_image(&p, 1024, true).unwrap();
        assert_eq!((with_up.width, with_up.height), (768, 384));

        let capped = load_target_image(&p, 200, true).unwrap();
        assert_eq!((capped.width, capped.height), (200, 100));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_target_image_with_forced_dims_overrides_no_upscale() {
        let dir = std::env::temp_dir().join("fp_turbo_forced_dims_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("small.png");
        let img = RgbaImage::from_pixel(200, 100, Rgba([120, 180, 240, 255]));
        img.save(&p).unwrap();

        let forced = load_target_image_with_dims(&p, 1024, false, Some((768, 384))).unwrap();
        assert_eq!((forced.width, forced.height), (768, 384));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn black_matted_white_shape_rim_is_decontaminated() {
        let dir = std::env::temp_dir().join("fp_turbo_decontam_rim_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("black_matted.png");
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 8..24 {
            for x in 8..24 {
                let is_rim = x == 8 || x == 23 || y == 8 || y == 23;
                if is_rim {
                    // Black-matted AA rim: darkened grey RGB with alpha >= 128
                    img.put_pixel(x, y, Rgba([140, 142, 143, 160]));
                } else {
                    img.put_pixel(x, y, Rgba([225, 228, 229, 255]));
                }
            }
        }
        img.save(&p).unwrap();

        let same_size = load_target_image_with_dims(&p, 0, false, None).unwrap();
        for px in same_size.rgba.chunks_exact(4) {
            if px[3] >= ALPHA_OPAQUE_THRESHOLD {
                assert!(
                    px[0] >= 220 && px[1] >= 220 && px[2] >= 220,
                    "dark rim pixel survived without resize: {:?}",
                    px
                );
            }
        }

        let upscaled = load_target_image_with_dims(&p, 0, false, Some((64, 64))).unwrap();
        for px in upscaled.rgba.chunks_exact(4) {
            if px[3] >= ALPHA_OPAQUE_THRESHOLD {
                assert!(
                    px[0] >= 220 && px[1] >= 220 && px[2] >= 220,
                    "dark rim pixel survived with upscale: {:?}",
                    px
                );
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn black_matted_thin_stroke_far_from_solid_is_unpremultiplied() {
        let dir = std::env::temp_dir().join("fp_turbo_unpremult_thin_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("thin_black_matted.png");
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 2..12 {
            for x in 2..12 {
                let is_rim = x == 2 || x == 11 || y == 2 || y == 11;
                if is_rim {
                    img.put_pixel(x, y, Rgba([113, 114, 115, 128]));
                } else {
                    img.put_pixel(x, y, Rgba([225, 228, 229, 255]));
                }
            }
        }
        // Thin stem >10px away from solid pixels, only reaching alpha=143..160
        for y in 20..28 {
            img.put_pixel(24, y, Rgba([126, 128, 128, 143]));
            img.put_pixel(25, y, Rgba([141, 143, 144, 160]));
        }
        img.save(&p).unwrap();

        let loaded = load_target_image_with_dims(&p, 0, false, None).unwrap();
        for y in 20..28 {
            for x in 24..=25 {
                let idx = (y * 32 + x) * 4;
                assert!(
                    loaded.rgba[idx] >= 220
                        && loaded.rgba[idx + 1] >= 220
                        && loaded.rgba[idx + 2] >= 220,
                    "thin black-matted stem stayed dark at ({x},{y}): {:?}",
                    &loaded.rgba[idx..idx + 4]
                );
            }
        }

        // Straight-alpha image with bright RGB at low alpha must not be altered
        let straight_p = dir.join("straight_alpha.png");
        let mut straight = RgbaImage::from_pixel(24, 24, Rgba([0, 0, 0, 0]));
        for y in 4..10 {
            for x in 4..10 {
                straight.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        for y in 14..20 {
            for x in 14..20 {
                straight.put_pixel(x, y, Rgba([255, 0, 0, 128]));
            }
        }
        straight.save(&straight_p).unwrap();
        let loaded_straight = load_target_image_with_dims(&straight_p, 0, false, None).unwrap();
        let idx = (16 * 24 + 16) * 4;
        assert_eq!(&loaded_straight.rgba[idx..idx + 4], &[255, 0, 0, 128]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn heal_isolated_alpha_pinholes_closes_single_interior_notch_only() {
        let mut rgba = vec![0u8; 7 * 7 * 4];
        for y in 1..6 {
            for x in 1..6 {
                let idx = (y * 7 + x) * 4;
                rgba[idx..idx + 4].copy_from_slice(&[225, 228, 229, 255]);
            }
        }
        // Interior pinhole surrounded by 4 opaque neighbors
        let pin = (3 * 7 + 3) * 4;
        rgba[pin + 3] = 110;
        // Exterior rim pixel with only 1 opaque neighbor
        let ext = (0 * 7 + 3) * 4;
        rgba[ext + 3] = 110;

        heal_isolated_alpha_pinholes(&mut rgba, 7, 7);
        assert_eq!(rgba[pin + 3], ALPHA_OPAQUE_THRESHOLD);
        assert_eq!(rgba[ext + 3], 110);
    }

    #[test]
    fn transparent_upscale_clamps_rim_overshoot_without_ringing() {
        let dir = std::env::temp_dir().join("fp_turbo_rim_overshoot_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("rim_overshoot.png");
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 8..24 {
            for x in 8..24 {
                let is_rim = x == 8 || x == 23 || y == 8 || y == 23;
                if is_rim {
                    img.put_pixel(x, y, Rgba([235, 238, 239, 255]));
                } else {
                    img.put_pixel(x, y, Rgba([224, 227, 228, 255]));
                }
            }
        }
        img.save(&p).unwrap();

        let upscaled = load_target_image_with_dims(&p, 0, false, Some((64, 64))).unwrap();
        for px in upscaled.rgba.chunks_exact(4) {
            if px[3] >= ALPHA_OPAQUE_THRESHOLD {
                assert!(
                    px[0] <= 228 && px[1] <= 231 && px[2] <= 232,
                    "rim overshoot survived upscale: {:?}",
                    px
                );
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn straight_alpha_colored_glow_is_preserved_adjacent_to_opaque_white() {
        let dir = std::env::temp_dir().join("fp_turbo_straight_glow_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("straight_glow.png");
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        // Opaque white core
        for y in 10..22 {
            for x in 10..22 {
                img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        // Semi-transparent blue glow (alpha=180) adjacent to white core
        for y in 7..25 {
            for x in 7..25 {
                if !(10..22).contains(&x) || !(10..22).contains(&y) {
                    img.put_pixel(x, y, Rgba([30, 140, 255, 180]));
                }
            }
        }
        img.save(&p).unwrap();

        let loaded = load_target_image_with_dims(&p, 0, false, None).unwrap();
        let glow_idx = (8 * 32 + 8) * 4;
        assert_eq!(
            &loaded.rgba[glow_idx..glow_idx + 4],
            &[30, 140, 255, 180],
            "straight-alpha colored glow was overwritten"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_subject_mask_resizes_and_normalizes_to_unit_range() {
        let dir = std::env::temp_dir().join("fp_turbo_subject_mask_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("mask.png");
        let mut mask_img = image::GrayImage::new(4, 2);
        mask_img.put_pixel(0, 0, image::Luma([0]));
        mask_img.put_pixel(1, 0, image::Luma([128]));
        mask_img.put_pixel(2, 0, image::Luma([255]));
        mask_img.put_pixel(3, 0, image::Luma([255]));
        mask_img.put_pixel(0, 1, image::Luma([0]));
        mask_img.put_pixel(1, 1, image::Luma([128]));
        mask_img.put_pixel(2, 1, image::Luma([255]));
        mask_img.put_pixel(3, 1, image::Luma([255]));
        mask_img.save(&p).unwrap();

        let exact = load_subject_mask(&p, 4, 2).unwrap();
        assert_eq!(exact.len(), 8);
        assert_eq!(exact[0], 0.0);
        assert!((exact[1] - (128.0 / 255.0)).abs() < 1e-4);
        assert_eq!(exact[2], 1.0);

        let resized = load_subject_mask(&p, 8, 4).unwrap();
        assert_eq!(resized.len(), 32);
        assert!(resized.iter().all(|&v| (0.0..=1.0).contains(&v)));
        assert!(resized[0] < 0.05);
        assert!(resized[7] > 0.95);

        assert!(load_subject_mask(&p, 0, 4).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    fn seq_bleed_reference(
        rgba: &mut [u8],
        width: u32,
        height: u32,
        passes: usize,
        alpha_threshold: u8,
    ) {
        let w = width as usize;
        let h = height as usize;
        let total = w * h;
        let mut known = vec![false; total];
        let mut frontier = Vec::new();
        for (i, px) in rgba[..total * 4].chunks_exact(4).enumerate() {
            if px[3] >= alpha_threshold {
                known[i] = true;
                frontier.push(i);
            }
        }
        if frontier.is_empty() {
            return;
        }
        let unlimited = passes == 0 || passes == usize::MAX;
        let mut depth = 0usize;
        let mut sums = vec![[0u32; 3]; total];
        let mut counts = vec![0u8; total];
        while !frontier.is_empty() && (unlimited || depth < passes) {
            let mut candidates = Vec::new();
            for &idx in &frontier {
                let x = idx % w;
                let y = idx / w;
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let ni = ny * w + nx;
                        if !known[ni] {
                            if counts[ni] == 0 {
                                candidates.push(ni);
                            }
                            sums[ni][0] += rgba[idx * 4] as u32;
                            sums[ni][1] += rgba[idx * 4 + 1] as u32;
                            sums[ni][2] += rgba[idx * 4 + 2] as u32;
                            counts[ni] += 1;
                        }
                    }
                }
            }
            for &idx in &candidates {
                let count = counts[idx] as u32;
                if count > 0 {
                    rgba[idx * 4] = (sums[idx][0] / count) as u8;
                    rgba[idx * 4 + 1] = (sums[idx][1] / count) as u8;
                    rgba[idx * 4 + 2] = (sums[idx][2] / count) as u8;
                    known[idx] = true;
                }
                sums[idx] = [0; 3];
                counts[idx] = 0;
            }
            frontier = candidates;
            depth += 1;
        }
    }

    #[test]
    fn parallel_image_preprocessing_matches_sequential_bit_for_bit() {
        let w = 600u32;
        let h = 600u32;
        assert!(
            (w as usize) * (h as usize) >= PARALLEL_PIXEL_THRESHOLD,
            "test must exceed parallel threshold"
        );
        let mut base = vec![0u8; (w as usize) * (h as usize) * 4];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let dx = x as i32 - 300;
                let dy = y as i32 - 300;
                let r2 = dx * dx + dy * dy;
                if r2 <= 180 * 180 {
                    let r = ((x * 3 + y) % 256) as u8;
                    let g = ((x + y * 5) % 256) as u8;
                    let b = ((x * 7 + y * 2) % 256) as u8;
                    base[idx] = r;
                    base[idx + 1] = g;
                    base[idx + 2] = b;
                    base[idx + 3] = 255;
                } else if r2 <= 195 * 195 {
                    let a = 110u8;
                    base[idx] = ((200u16 * a as u16) / 255) as u8;
                    base[idx + 1] = ((120u16 * a as u16) / 255) as u8;
                    base[idx + 2] = ((80u16 * a as u16) / 255) as u8;
                    base[idx + 3] = a;
                }
            }
        }
        // Add isolated pinhole inside opaque region
        let pin = ((250 * w + 250) * 4) as usize;
        base[pin + 3] = 110;

        let mut par_unpremul = base.clone();
        assert!(unpremultiply_if_black_matted(&mut par_unpremul));

        let mut seq_bleed = par_unpremul.clone();
        let mut par_bleed = par_unpremul.clone();
        seq_bleed_reference(&mut seq_bleed, w, h, 8, ALPHA_OPAQUE_THRESHOLD);
        bleed_transparent_rgb(&mut par_bleed, w, h, 8);
        assert_eq!(par_bleed, seq_bleed, "parallel bleed diverged from reference");

        let mut par_pin = par_bleed.clone();
        heal_isolated_alpha_pinholes(&mut par_pin, w, h);
        assert_eq!(par_pin[pin + 3], ALPHA_OPAQUE_THRESHOLD);

        let mut par_rim = par_pin.clone();
        clamp_opaque_rim_overshoot(&mut par_rim, w, h);
        // Verify deterministic repeat
        let mut par_rim2 = par_pin.clone();
        clamp_opaque_rim_overshoot(&mut par_rim2, w, h);
        assert_eq!(par_rim, par_rim2);
    }
}
