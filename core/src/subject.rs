//! Native Rust Subject Focus auto-detail resolver and pure-Rust foreground saliency detector.
//!
//! Parity with `src/preprocess/subject_auto.py` and core mask/overlay APIs of
//! `src/preprocess/subject_mask.py` (zero OpenCV / zero Python required).

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::{DynamicImage, GrayImage, ImageFormat, Rgba, RgbaImage};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

pub const ENGINE_SUBJECT_MIN: f64 = 0.50;
pub const ENGINE_SUBJECT_MAX: f64 = 4.00;
pub const ENGINE_BG_MIN: f64 = 0.20;
pub const ENGINE_BG_MAX: f64 = 1.50;

pub const AUTO_SUBJECT_MIN: f64 = 1.00;
pub const AUTO_SUBJECT_MAX: f64 = 3.50;
pub const AUTO_BG_MIN: f64 = 0.20;
pub const AUTO_BG_MAX: f64 = 1.00;

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn parse_float(raw: Option<&Value>, default: f64) -> f64 {
    let Some(val) = raw else {
        return default;
    };
    let parsed = match val {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        Value::Bool(_) | Value::Null | Value::Array(_) | Value::Object(_) => None,
    };
    parsed.filter(|f| f.is_finite()).unwrap_or(default)
}

fn parse_int(raw: Option<&Value>, default: i64) -> i64 {
    let Some(val) = raw else {
        return default;
    };
    match val {
        Value::Number(n) => n
            .as_f64()
            .filter(|f| f.is_finite())
            .map(|f| f.round() as i64)
            .unwrap_or(default),
        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .map(|f| f.round() as i64)
            .unwrap_or(default),
        _ => default,
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SubjectDetailResult {
    pub enabled: bool,
    pub mode: String,
    pub subject_detail: f64,
    pub bg_detail: f64,
    pub ratio: f64,
}

/// Deterministic auto-resolver matching `src/preprocess/subject_auto.py::compute_auto_subject_detail`.
pub fn compute_auto_subject_detail(
    settings: &Map<String, Value>,
    mask_coverage: Option<f64>,
) -> (f64, f64, f64) {
    let stop_at = clamp(parse_float(settings.get("stopAt"), 1800.0), 64.0, 3000.0);
    let perceptual_weight = clamp(
        parse_float(settings.get("perceptualWeight"), 0.45),
        0.0,
        2.0,
    );
    let max_resolution = parse_int(settings.get("maxResolution"), 1800);
    let batch_k = parse_int(settings.get("batchK"), 0);

    let layer_t = clamp((stop_at - 800.0) / (2950.0 - 800.0), 0.0, 1.0);
    let mut bg = 0.44 + 0.34 * layer_t;

    let pw_factor = clamp(perceptual_weight / 0.40, 0.0, 1.0);
    let mut fg = (1.90 - 0.25 * layer_t) * (1.0 - pw_factor) + (2.15 - 0.50 * layer_t) * pw_factor;

    if max_resolution >= 2400 {
        fg += 0.05;
    }
    if batch_k == 1 {
        fg += 0.05;
    }

    if let Some(cov_raw) = mask_coverage {
        if cov_raw.is_finite() && cov_raw > 0.0 && cov_raw < 1.0 {
            let cov = clamp(cov_raw, 0.01, 0.99);
            if cov < 0.15 {
                let scale = (0.15 - cov) / 0.15;
                fg += 0.30 * scale;
                bg += 0.08 * scale;
            } else if cov > 0.70 {
                let scale = (cov - 0.70) / 0.30;
                fg -= 0.25 * scale;
            }
        }
    }

    let fg_out = round2(clamp(fg, AUTO_SUBJECT_MIN, AUTO_SUBJECT_MAX));
    let bg_out = round2(clamp(bg, AUTO_BG_MIN, AUTO_BG_MAX));
    let ratio = round2(fg_out / bg_out.max(0.01));
    (fg_out, bg_out, ratio)
}

/// Resolve effective Subject Focus parameters for Auto or Manual mode.
pub fn resolve_subject_detail_values(
    subject_focus: Option<&Map<String, Value>>,
    settings: &Map<String, Value>,
    mask_coverage: Option<f64>,
) -> SubjectDetailResult {
    let empty = Map::new();
    let sf = subject_focus.unwrap_or(&empty);
    let enabled = sf.get("enabled").and_then(Value::as_bool).unwrap_or(false);
    let raw_mode = sf
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();
    let mode = if raw_mode == "manual" {
        "manual".to_string()
    } else {
        "auto".to_string()
    };

    if mode == "manual" {
        let fg = round2(clamp(
            parse_float(
                sf.get("subject_detail").or_else(|| sf.get("subjectDetail")),
                2.00,
            ),
            ENGINE_SUBJECT_MIN,
            ENGINE_SUBJECT_MAX,
        ));
        let bg = round2(clamp(
            parse_float(sf.get("bg_detail").or_else(|| sf.get("bgDetail")), 0.55),
            ENGINE_BG_MIN,
            ENGINE_BG_MAX,
        ));
        return SubjectDetailResult {
            enabled,
            mode,
            subject_detail: fg,
            bg_detail: bg,
            ratio: round2(fg / bg.max(0.01)),
        };
    }

    let (fg, bg, ratio) = compute_auto_subject_detail(settings, mask_coverage);
    SubjectDetailResult {
        enabled,
        mode,
        subject_detail: fg,
        bg_detail: bg,
        ratio,
    }
}

pub fn compute_auto_subject_detail_from_strings(
    settings: &HashMap<String, String>,
    mask_coverage: Option<f64>,
) -> (f64, f64, f64) {
    let map: Map<String, Value> = settings
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    compute_auto_subject_detail(&map, mask_coverage)
}

/// Compute opaque-pixel coverage fraction in `0.0..=1.0`.
pub fn mask_coverage(mask: &GrayImage) -> f64 {
    let total = mask.len();
    if total == 0 {
        return 0.0;
    }
    let fg: u64 = mask.as_raw().iter().map(|&v| u64::from(v >= 128)).sum();
    fg as f64 / total as f64
}

/// High-quality pure-Rust foreground saliency detector using:
/// 1. Alpha-channel shortcut when the image has meaningful transparency.
/// 2. Border color clustering (median/mean background prototype across 4 edges)
///    in perceptual weighted RGB space + local gradient magnitude boost +
///    soft center prior, followed by separable box blur smoothing and Otsu thresholding.
pub fn detect_subject_mask_native(img: &DynamicImage) -> GrayImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return GrayImage::new(w.max(1), h.max(1));
    }

    // 1. Check if alpha channel already separates subject from transparent background.
    let mut transparent = 0usize;
    let total = (w as usize) * (h as usize);
    for px in rgba.pixels() {
        if px[3] < 220 {
            transparent += 1;
        }
    }
    if transparent > total / 20 && transparent < total * 19 / 20 {
        let mut mask = GrayImage::new(w, h);
        for (x, y, px) in rgba.enumerate_pixels() {
            mask.put_pixel(x, y, image::Luma([px[3]]));
        }
        return mask;
    }

    // 2. Sample border strips to estimate background color distribution.
    let border = (w.min(h) / 16).clamp(2, 24);
    let mut bg_samples: Vec<[f32; 3]> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x < border || x >= w - border || y < border || y >= h - border {
                let p = rgba.get_pixel(x, y);
                bg_samples.push([p[0] as f32, p[1] as f32, p[2] as f32]);
            }
        }
    }
    let mut bg_mean = [0.0f32; 3];
    if !bg_samples.is_empty() {
        for s in &bg_samples {
            bg_mean[0] += s[0];
            bg_mean[1] += s[1];
            bg_mean[2] += s[2];
        }
        let inv = 1.0 / bg_samples.len() as f32;
        bg_mean[0] *= inv;
        bg_mean[1] *= inv;
        bg_mean[2] *= inv;
    }
    let mut bg_var = 0.0f32;
    if !bg_samples.is_empty() {
        for s in &bg_samples {
            let d = color_dist_sq(*s, bg_mean);
            bg_var += d;
        }
        bg_var = (bg_var / bg_samples.len() as f32).sqrt().max(18.0);
    } else {
        bg_var = 36.0;
    }

    // 3. Per-pixel saliency combining border color contrast, edge energy, and soft center prior.
    let mut sal = vec![0.0f32; total];
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let rx = (w as f32 * 0.5).max(1.0);
    let ry = (h as f32 * 0.5).max(1.0);

    for y in 0..h {
        let ny = (y as f32 - cy) / ry;
        for x in 0..w {
            let nx = (x as f32 - cx) / rx;
            let center_prior = (1.0 - 0.55 * (nx * nx + ny * ny).min(1.8)).clamp(0.15, 1.0);

            let p = rgba.get_pixel(x, y);
            let c = [p[0] as f32, p[1] as f32, p[2] as f32];
            let dist = color_dist_sq(c, bg_mean).sqrt() / (bg_var * 2.2);

            let grad = if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let pl = rgba.get_pixel(x - 1, y);
                let pr = rgba.get_pixel(x + 1, y);
                let pu = rgba.get_pixel(x, y - 1);
                let pd = rgba.get_pixel(x, y + 1);
                let gx = ((pr[0] as f32 - pl[0] as f32).abs()
                    + (pr[1] as f32 - pl[1] as f32).abs()
                    + (pr[2] as f32 - pl[2] as f32).abs())
                    / (3.0 * 255.0);
                let gy = ((pd[0] as f32 - pu[0] as f32).abs()
                    + (pd[1] as f32 - pu[1] as f32).abs()
                    + (pd[2] as f32 - pu[2] as f32).abs())
                    / (3.0 * 255.0);
                (gx + gy).min(1.0)
            } else {
                0.0
            };

            let score = (dist.clamp(0.0, 1.5) * 0.78 + grad * 0.45) * center_prior;
            sal[(y * w + x) as usize] = score;
        }
    }

    // 4. Smooth saliency map (two separable box passes).
    let radius = (w.min(h) / 64).clamp(1, 5) as usize;
    let smoothed = box_blur_f32(&sal, w as usize, h as usize, radius);

    // 5. Normalize to 0..255 and apply Otsu threshold with gentle feathering.
    let mut max_s = 0.0f32;
    for &v in &smoothed {
        if v > max_s {
            max_s = v;
        }
    }
    let scale = if max_s > 1e-5 { 255.0 / max_s } else { 0.0 };
    let u8_map: Vec<u8> = smoothed
        .iter()
        .map(|&v| (v * scale).round().clamp(0.0, 255.0) as u8)
        .collect();
    let thresh = otsu_threshold(&u8_map).clamp(48, 200) as f32;

    let mut mask = GrayImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let v = u8_map[(y * w + x) as usize] as f32;
            let soft = ((v - (thresh - 18.0)) / 36.0).clamp(0.0, 1.0);
            mask.put_pixel(x, y, image::Luma([(soft * 255.0).round() as u8]));
        }
    }
    mask
}

fn color_dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    // Perceptual redmean-weighted RGB distance.
    let r_mean = (a[0] + b[0]) * 0.5;
    (2.0 + r_mean / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - r_mean) / 256.0) * db * db
}

fn box_blur_f32(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0f32; w * h];
    let mut dst = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(w - 1);
            let mut sum = 0.0f32;
            for xx in x0..=x1 {
                sum += src[row + xx];
            }
            tmp[row + x] = sum / (x1 - x0 + 1) as f32;
        }
    }
    for y in 0..h {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius).min(h - 1);
        let count = (y1 - y0 + 1) as f32;
        for x in 0..w {
            let mut sum = 0.0f32;
            for yy in y0..=y1 {
                sum += tmp[yy * w + x];
            }
            dst[y * w + x] = sum / count;
        }
    }
    dst
}

fn otsu_threshold(data: &[u8]) -> u8 {
    let mut hist = [0u64; 256];
    for &v in data {
        hist[v as usize] += 1;
    }
    let total = data.len() as f64;
    if total == 0.0 {
        return 128;
    }
    let mut sum_all = 0.0f64;
    for (i, &c) in hist.iter().enumerate() {
        sum_all += (i as f64) * (c as f64);
    }
    let mut sum_b = 0.0f64;
    let mut w_b = 0.0f64;
    let mut best_var = -1.0f64;
    let mut best_t = 128u8;
    for (t, &c) in hist.iter().enumerate() {
        w_b += c as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += (t as f64) * (c as f64);
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let var_between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if var_between > best_var {
            best_var = var_between;
            best_t = t as u8;
        }
    }
    best_t
}

/// Encode a grayscale mask as a `data:image/png;base64,...` URL.
pub fn encode_mask_data_url(mask: &GrayImage) -> Result<String, String> {
    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(mask.clone())
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode mask PNG: {e}"))?;
    Ok(format!("data:image/png;base64,{}", B64.encode(buf.into_inner())))
}

/// Render a semi-transparent cyan/coral overlay highlighting the detected subject.
pub fn encode_overlay_data_url(mask: &GrayImage) -> Result<String, String> {
    let (w, h) = mask.dimensions();
    let mut rgba = RgbaImage::new(w, h);
    for (x, y, p) in mask.enumerate_pixels() {
        let m = p[0];
        if m >= 128 {
            rgba.put_pixel(x, y, Rgba([56, 189, 248, 86]));
        } else {
            rgba.put_pixel(x, y, Rgba([0, 0, 0, 110]));
        }
    }
    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba)
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode overlay PNG: {e}"))?;
    Ok(format!("data:image/png;base64,{}", B64.encode(buf.into_inner())))
}

/// Detect or load a cached subject mask for `image_path` and return a JSON payload
/// matching `LiquidGlassController.detect_subject_mask`.
pub fn detect_subject_mask_json(
    cache_dir: &Path,
    image_path: &Path,
    force_redetect: bool,
) -> Result<Value, String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create mask cache dir: {e}"))?;
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let cache_path: PathBuf = cache_dir.join(format!("{stem}.mask.png"));

    let cached = if !force_redetect && cache_path.is_file() {
        image::open(&cache_path).ok().map(|i| i.to_luma8())
    } else {
        None
    };

    let mask = match cached {
        Some(m) => m,
        None => {
            let img = image::open(image_path)
                .map_err(|e| format!("Failed to open '{}': {e}", image_path.display()))?;
            let detected = detect_subject_mask_native(&img);
            let _ = detected.save_with_format(&cache_path, ImageFormat::Png);
            detected
        }
    };

    let cov = mask_coverage(&mask);
    Ok(json!({
        "ok": true,
        "path": image_path.to_string_lossy(),
        "mask_path": cache_path.to_string_lossy(),
        "method": "cv",
        "edited": false,
        "coverage": cov,
        "mask_data_url": encode_mask_data_url(&mask)?,
        "overlay_data_url": encode_overlay_data_url(&mask)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_subject_detail_matches_python_formula() {
        let mut settings = Map::new();
        settings.insert("stopAt".to_string(), json!(1800));
        settings.insert("perceptualWeight".to_string(), json!(0.45));
        settings.insert("maxResolution".to_string(), json!(1800));
        settings.insert("batchK".to_string(), json!(0));
        let (fg, bg, ratio) = compute_auto_subject_detail(&settings, Some(0.30));
        assert!((fg - 1.92).abs() < 0.02);
        assert!((bg - 0.60).abs() < 0.02);
        assert!((ratio - 3.20).abs() < 0.05);
    }

    #[test]
    fn detects_centered_subject_against_uniform_background() {
        let mut img = RgbaImage::from_pixel(64, 64, Rgba([20, 20, 20, 255]));
        for y in 20..44 {
            for x in 20..44 {
                img.put_pixel(x, y, Rgba([240, 80, 60, 255]));
            }
        }
        let mask = detect_subject_mask_native(&DynamicImage::ImageRgba8(img));
        let cov = mask_coverage(&mask);
        assert!(cov > 0.05 && cov < 0.65, "unexpected coverage: {cov}");
        assert!(mask.get_pixel(32, 32)[0] > 200);
        assert!(mask.get_pixel(2, 2)[0] < 60);
    }
}
