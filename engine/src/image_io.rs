use crate::json_io::replace_file_with_retry;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageBuffer, Rgba, RgbaImage};
use std::fs;
use std::path::Path;

pub const ALPHA_OPAQUE_THRESHOLD: u8 = 128;

pub struct LoadedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub has_transparency: bool,
    pub background_color: [u8; 4],
}

pub fn bleed_transparent_rgb(rgba: &mut [u8], width: u32, height: u32, passes: usize) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 || passes == 0 {
        return;
    }

    let mut known: Vec<bool> = rgba
        .chunks_exact(4)
        .map(|px| px[3] >= ALPHA_OPAQUE_THRESHOLD)
        .collect();
    let mut next_rgba = rgba.to_vec();
    let mut next_known = known.clone();

    for _ in 0..passes {
        let mut changed = false;
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if known[idx] {
                    continue;
                }
                let mut sum_r = 0u32;
                let mut sum_g = 0u32;
                let mut sum_b = 0u32;
                let mut cnt = 0u32;

                let y0 = y.saturating_sub(1);
                let y1 = (y + 1).min(h - 1);
                let x0 = x.saturating_sub(1);
                let x1 = (x + 1).min(w - 1);
                for ny in y0..=y1 {
                    for nx in x0..=x1 {
                        let nidx = ny * w + nx;
                        if known[nidx] {
                            sum_r += rgba[nidx * 4] as u32;
                            sum_g += rgba[nidx * 4 + 1] as u32;
                            sum_b += rgba[nidx * 4 + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    next_rgba[idx * 4] = (sum_r / cnt) as u8;
                    next_rgba[idx * 4 + 1] = (sum_g / cnt) as u8;
                    next_rgba[idx * 4 + 2] = (sum_b / cnt) as u8;
                    next_known[idx] = true;
                    changed = true;
                }
            }
        }
        rgba.copy_from_slice(&next_rgba);
        known.copy_from_slice(&next_known);
        if !changed {
            break;
        }
    }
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
    let img = image::open(path)
        .map_err(|e| format!("failed to open image {}: {e}", path.display()))?;
    let (orig_w, orig_h) = img.dimensions();
    let max_dim = orig_w.max(orig_h);

    let (target_w, target_h, filter) = if let Some((fw, fh)) = forced_dims.filter(|&(w, h)| w > 0 && h > 0) {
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

    let rgba_img: RgbaImage = if let Some(filter_type) = filter {
        if raw_has_transparency {
            bleed_transparent_rgb(raw_rgba.as_mut(), orig_w, orig_h, 4);
        }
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
}
