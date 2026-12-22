//! Native Rust Subject Focus: `u2netp.onnx` neural-network segmentation via pure-Rust
//! `tract-onnx` (zero Python, zero external DLLs) with deterministic auto-detail resolution
//! and Python-parity composited preview overlay.

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::{DynamicImage, GrayImage, ImageFormat, Luma, Rgba, RgbaImage};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tract_onnx::prelude::*;

pub const ENGINE_SUBJECT_MIN: f64 = 0.50;
pub const ENGINE_SUBJECT_MAX: f64 = 4.00;
pub const ENGINE_BG_MIN: f64 = 0.20;
pub const ENGINE_BG_MAX: f64 = 1.50;

pub const AUTO_SUBJECT_MIN: f64 = 1.00;
pub const AUTO_SUBJECT_MAX: f64 = 3.50;
pub const AUTO_BG_MIN: f64 = 0.20;
pub const AUTO_BG_MAX: f64 = 1.00;

pub const U2NETP_FILENAME: &str = "u2netp.onnx";
const U2NETP_INPUT_SIZE: u32 = 320;
const IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const IMAGENET_STD: [f32; 3] = [0.229, 0.224, 0.225];
const PREVIEW_MAX_DIM: u32 = 1536;

type CachedPlan = std::sync::Arc<TypedRunnableModel>;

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

fn load_u2netp_plan(model_path: &Path) -> Result<CachedPlan, String> {
    let model = tract_onnx::onnx()
        .model_for_path(model_path)
        .map_err(|e| format!("Failed to load ONNX model '{}': {e}", model_path.display()))?
        .with_input_fact(
            0,
            f32::fact([1, 3, U2NETP_INPUT_SIZE as usize, U2NETP_INPUT_SIZE as usize]).into(),
        )
        .map_err(|e| format!("Failed to set ONNX input fact: {e}"))?
        .into_optimized()
        .map_err(|e| format!("Failed to optimize ONNX model: {e}"))?
        .into_runnable()
        .map_err(|e| format!("Failed to build runnable ONNX plan: {e}"))?;
    Ok(model)
}

/// Run `u2netp.onnx` salient-object segmentation matching Python's `_detect_subject_mask_onnx`
/// (`320x320` bilinear resize, ImageNet mean/std normalization, min-max scaling, bilinear upsample).
pub fn detect_subject_mask_onnx(img: &DynamicImage, model_path: &Path) -> Result<GrayImage, String> {
    let rgba = img.to_rgba8();
    let (orig_w, orig_h) = rgba.dimensions();
    if orig_w == 0 || orig_h == 0 {
        return Err("Image has zero dimensions".to_string());
    }

    // Resize RGB to 320x320 using bilinear (Triangle) interpolation.
    let resized = image::imageops::resize(
        &rgba,
        U2NETP_INPUT_SIZE,
        U2NETP_INPUT_SIZE,
        image::imageops::FilterType::Triangle,
    );

    let sz = U2NETP_INPUT_SIZE as usize;
    let plane = sz * sz;
    let mut nchw = vec![0.0f32; 3 * plane];
    for y in 0..sz {
        for x in 0..sz {
            let px = resized.get_pixel(x as u32, y as u32);
            let idx = y * sz + x;
            nchw[idx] = (px[0] as f32 / 255.0 - IMAGENET_MEAN[0]) / IMAGENET_STD[0];
            nchw[plane + idx] = (px[1] as f32 / 255.0 - IMAGENET_MEAN[1]) / IMAGENET_STD[1];
            nchw[2 * plane + idx] = (px[2] as f32 / 255.0 - IMAGENET_MEAN[2]) / IMAGENET_STD[2];
        }
    }

    let input: Tensor = tract_ndarray::Array4::from_shape_vec((1, 3, sz, sz), nchw)
        .map_err(|e| format!("Failed to construct input tensor: {e}"))?
        .into();

    let plan = load_u2netp_plan(model_path)?;

    let outputs = plan
        .run(tvec!(input.into()))
        .map_err(|e| format!("u2netp.onnx inference failed: {e}"))?;
    drop(plan);
    let out_tensor = outputs
        .first()
        .ok_or_else(|| "u2netp.onnx returned no outputs".to_string())?;
    let plain = out_tensor
        .try_as_plain_ram()
        .map_err(|e| format!("u2netp.onnx output tensor is not plain RAM: {e}"))?;
    let slice = plain
        .as_slice::<f32>()
        .map_err(|e| format!("u2netp.onnx output tensor is not f32: {e}"))?;

    if slice.len() < plane {
        return Err(format!(
            "u2netp.onnx output too small: {} < {}",
            slice.len(),
            plane
        ));
    }
    let pred = &slice[..plane];

    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for &v in pred {
        if v.is_finite() {
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
        }
    }
    if !lo.is_finite() || !hi.is_finite() || (hi - lo) < 1e-6 {
        return Err("u2netp.onnx produced a degenerate output map".to_string());
    }

    let inv_span = 1.0 / (hi - lo);
    let mut mask_small = GrayImage::new(U2NETP_INPUT_SIZE, U2NETP_INPUT_SIZE);
    for y in 0..sz {
        for x in 0..sz {
            let norm = ((pred[y * sz + x] - lo) * inv_span).clamp(0.0, 1.0);
            let v = (norm * 255.0).round().clamp(0.0, 255.0) as u8;
            mask_small.put_pixel(x as u32, y as u32, Luma([v]));
        }
    }

    let mut mask = if (orig_w, orig_h) != (U2NETP_INPUT_SIZE, U2NETP_INPUT_SIZE) {
        image::imageops::resize(&mask_small, orig_w, orig_h, image::imageops::FilterType::Triangle)
    } else {
        mask_small
    };

    // Respect source alpha channel if the image has real transparency.
    let total = (orig_w as usize) * (orig_h as usize);
    let transparent = rgba.pixels().filter(|p| p[3] < 220).count();
    if transparent > total / 20 && transparent < total {
        for (x, y, px) in rgba.enumerate_pixels() {
            let a = px[3] as f32 / 255.0;
            let m = mask.get_pixel(x, y)[0] as f32;
            mask.put_pixel(x, y, Luma([(m * a).round().clamp(0.0, 255.0) as u8]));
        }
    }

    Ok(mask)
}

/// Fallback pure-Rust foreground saliency detector used ONLY when `u2netp.onnx` is unavailable.
pub fn detect_subject_mask_native(img: &DynamicImage) -> GrayImage {
    let rgba_full = img.to_rgba8();
    let (fw, fh) = rgba_full.dimensions();
    if fw == 0 || fh == 0 {
        return GrayImage::new(fw.max(1), fh.max(1));
    }

    let mut transparent = 0usize;
    let total_full = (fw as usize) * (fh as usize);
    for px in rgba_full.pixels() {
        if px[3] < 220 {
            transparent += 1;
        }
    }
    if transparent > total_full / 20 && transparent < total_full {
        let mut mask = GrayImage::new(fw, fh);
        for (x, y, px) in rgba_full.enumerate_pixels() {
            mask.put_pixel(x, y, Luma([px[3]]));
        }
        return mask;
    }

    let max_dim = fw.max(fh);
    let rgba = if max_dim > 320 {
        let scale = 320.0 / max_dim as f32;
        let nw = (fw as f32 * scale).round().max(1.0) as u32;
        let nh = (fh as f32 * scale).round().max(1.0) as u32;
        image::imageops::resize(&rgba_full, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        rgba_full
    };
    let (w, h) = rgba.dimensions();
    let total = (w as usize) * (h as usize);

    let border = (w.min(h) / 16).clamp(1, 16);
    let mut rs: Vec<u8> = Vec::new();
    let mut gs: Vec<u8> = Vec::new();
    let mut bs: Vec<u8> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x < border || x >= w - border || y < border || y >= h - border {
                let p = rgba.get_pixel(x, y);
                rs.push(p[0]);
                gs.push(p[1]);
                bs.push(p[2]);
            }
        }
    }
    let bg_mean = if !rs.is_empty() {
        rs.sort_unstable();
        gs.sort_unstable();
        bs.sort_unstable();
        let mid = rs.len() / 2;
        [rs[mid] as f32, gs[mid] as f32, bs[mid] as f32]
    } else {
        [0.0, 0.0, 0.0]
    };

    let mut sal = vec![0.0f32; total];
    for y in 0..h {
        for x in 0..w {
            let p = rgba.get_pixel(x, y);
            let c = [p[0] as f32, p[1] as f32, p[2] as f32];
            sal[(y * w + x) as usize] = color_dist_sq(c, bg_mean).sqrt();
        }
    }
    let radius = (w.min(h) / 64).clamp(1, 4) as usize;
    let smoothed = box_blur_f32(&box_blur_f32(&sal, w as usize, h as usize, radius), w as usize, h as usize, radius);

    let mut max_s = 0.0f32;
    for &v in &smoothed {
        if v > max_s {
            max_s = v;
        }
    }
    if max_s < 8.0 {
        return GrayImage::from_pixel(fw, fh, Luma([255]));
    }
    let scale = 255.0 / max_s;
    let u8_map: Vec<u8> = smoothed.iter().map(|&v| (v * scale).round().clamp(0.0, 255.0) as u8).collect();
    let thresh = otsu_threshold(&u8_map).clamp(48, 200) as f32;

    let mut mask_small = GrayImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let v = u8_map[(y * w + x) as usize] as f32;
            let soft = ((v - (thresh - 18.0)) / 36.0).clamp(0.0, 1.0);
            mask_small.put_pixel(x, y, Luma([(soft * 255.0).round() as u8]));
        }
    }
    if (w, h) != (fw, fh) {
        image::imageops::resize(&mask_small, fw, fh, image::imageops::FilterType::Triangle)
    } else {
        mask_small
    }
}

fn color_dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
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

fn resize_for_preview(img: &RgbaImage, max_dim: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let biggest = w.max(h);
    if biggest <= max_dim {
        return img.clone();
    }
    let scale = max_dim as f32 / biggest as f32;
    let nw = (w as f32 * scale).round().max(1.0) as u32;
    let nh = (h as f32 * scale).round().max(1.0) as u32;
    image::imageops::resize(img, nw, nh, image::imageops::FilterType::Triangle)
}

/// Encode a grayscale mask as a `data:image/png;base64,...` URL (capped at `PREVIEW_MAX_DIM`).
pub fn encode_mask_data_url(mask: &GrayImage) -> Result<String, String> {
    let (w, h) = mask.dimensions();
    let out = if w.max(h) > PREVIEW_MAX_DIM {
        let scale = PREVIEW_MAX_DIM as f32 / w.max(h) as f32;
        let nw = (w as f32 * scale).round().max(1.0) as u32;
        let nh = (h as f32 * scale).round().max(1.0) as u32;
        image::imageops::resize(mask, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        mask.clone()
    };
    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(out)
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode mask PNG: {e}"))?;
    Ok(format!("data:image/png;base64,{}", B64.encode(buf.into_inner())))
}

/// Build a composited subject preview overlay matching Python's `_build_overlay_data_url`:
/// dimmed background + slightly boosted subject + crisp cyan-gold contour edge.
/// (The Generate tab replaces `preview_texture` with this texture when overlay is enabled.)
pub fn encode_composited_overlay_data_url(
    source_img: &DynamicImage,
    mask: &GrayImage,
) -> Result<String, String> {
    let small_src = resize_for_preview(&source_img.to_rgba8(), PREVIEW_MAX_DIM);
    let (sw, sh) = small_src.dimensions();
    let small_mask = if mask.dimensions() != (sw, sh) {
        image::imageops::resize(mask, sw, sh, image::imageops::FilterType::Triangle)
    } else {
        mask.clone()
    };

    let mut comp = RgbaImage::new(sw, sh);
    for y in 0..sh {
        for x in 0..sw {
            let p = small_src.get_pixel(x, y);
            let r = p[0] as f32;
            let g = p[1] as f32;
            let b = p[2] as f32;

            // Python parity: BGR [28, 16, 14] -> RGB [14, 16, 28]; BGR [0, 8, 14] -> RGB [14, 8, 0]
            let bg_r = r * 0.35 + 14.0 * 0.65;
            let bg_g = g * 0.35 + 16.0 * 0.65;
            let bg_b = b * 0.35 + 28.0 * 0.65;

            let fg_r = (r * 1.04 + 14.0).clamp(0.0, 255.0);
            let fg_g = (g * 1.04 + 8.0).clamp(0.0, 255.0);
            let fg_b = (b * 1.04).clamp(0.0, 255.0);

            let m = small_mask.get_pixel(x, y)[0] as f32 / 255.0;
            let out_r = (bg_r * (1.0 - m) + fg_r * m).round().clamp(0.0, 255.0) as u8;
            let out_g = (bg_g * (1.0 - m) + fg_g * m).round().clamp(0.0, 255.0) as u8;
            let out_b = (bg_b * (1.0 - m) + fg_b * m).round().clamp(0.0, 255.0) as u8;
            comp.put_pixel(x, y, Rgba([out_r, out_g, out_b, 255]));
        }
    }

    // Draw 3x3 morphological-gradient contour in cyan-gold (BGR [255, 200, 70] -> RGB [70, 200, 255]).
    let bin: Vec<bool> = small_mask.as_raw().iter().map(|&v| v >= 128).collect();
    let w_usize = sw as usize;
    let h_usize = sh as usize;
    if w_usize == 0 || h_usize == 0 {
        return Err("Image dimensions must be > 0".to_string());
    }
    for y in 0..h_usize {
        for x in 0..w_usize {
            let mut min_b = true;
            let mut max_b = false;
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(h_usize - 1);
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w_usize - 1);
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    let v = bin[yy * w_usize + xx];
                    if v {
                        max_b = true;
                    } else {
                        min_b = false;
                    }
                }
            }
            if max_b && !min_b {
                comp.put_pixel(x as u32, y as u32, Rgba([70, 200, 255, 255]));
            }
        }
    }

    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(comp)
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode overlay PNG: {e}"))?;
    Ok(format!("data:image/png;base64,{}", B64.encode(buf.into_inner())))
}

/// Versioned mask cache path so older heuristic/u2netp masks upgrade cleanly to `BiRefNet_lite`.
pub fn mask_cache_path(cache_dir: &Path, image_path: &Path) -> PathBuf {
    let id = crate::workspace::image_workspace_id(image_path);
    cache_dir.join(format!("{id}.birefnet_v3.mask.png"))
}

/// Apply soft separable box-blur feathering (`2` passes approximates a Gaussian kernel).
pub fn apply_feather(mask: &GrayImage, feather_px: u32) -> GrayImage {
    let radius = feather_px.min(24) as usize;
    if radius == 0 || mask.width() == 0 || mask.height() == 0 {
        return mask.clone();
    }
    let w = mask.width() as usize;
    let h = mask.height() as usize;
    let src: Vec<f32> = mask.as_raw().iter().map(|&v| v as f32).collect();
    let pass1 = box_blur_f32(&src, w, h, radius);
    let pass2 = box_blur_f32(&pass1, w, h, radius);
    let raw: Vec<u8> = pass2
        .into_iter()
        .map(|v| v.round().clamp(0.0, 255.0) as u8)
        .collect();
    GrayImage::from_raw(mask.width(), mask.height(), raw).unwrap_or_else(|| mask.clone())
}

/// Try BiRefNet_lite (via `ort`) first when available under `model_path`'s parent directory,
/// falling back cleanly to `u2netp.onnx` (`tract-onnx`) and then pure-Rust CV saliency.
fn detect_best_subject_mask(
    source_img: &DynamicImage,
    model_path: Option<&Path>,
) -> (GrayImage, &'static str) {
    if let Some(mp) = model_path {
        if let Some(models_dir) = mp.parent() {
            let bi_path = crate::ai_seg::birefnet_model_path(models_dir);
            if bi_path.is_file() {
                if let Ok(m) = crate::ai_seg::detect_subject_mask_birefnet(source_img, &bi_path) {
                    return (m, "birefnet");
                }
            }
        }
        if mp.is_file() {
            if let Ok(m) = detect_subject_mask_onnx(source_img, mp) {
                return (m, "onnx");
            }
        }
    }
    (detect_subject_mask_native(source_img), "cv")
}

/// Ensure a mask PNG file exists on disk for `image_path` (using cache if fresh, else detecting now).
pub fn ensure_subject_mask_file(
    cache_dir: &Path,
    image_path: &Path,
    model_path: Option<&Path>,
) -> Result<(PathBuf, f64), String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create mask cache dir: {e}"))?;
    let cache_path = mask_cache_path(cache_dir, image_path);
    if is_cache_fresh(&cache_path, image_path) {
        if let Ok(img) = image::open(&cache_path) {
            let m = img.to_luma8();
            return Ok((cache_path, mask_coverage(&m)));
        }
    }
    let source_img = image::open(image_path)
        .map_err(|e| format!("Failed to open '{}': {e}", image_path.display()))?;
    let (mask, _) = detect_best_subject_mask(&source_img, model_path);
    mask.save_with_format(&cache_path, ImageFormat::Png)
        .map_err(|e| format!("Failed to save subject mask '{}': {e}", cache_path.display()))?;
    Ok((cache_path, mask_coverage(&mask)))
}

fn is_cache_fresh(cache_path: &Path, source_path: &Path) -> bool {
    let (Ok(cm), Ok(sm)) = (fs::metadata(cache_path), fs::metadata(source_path)) else {
        return false;
    };
    match (cm.modified(), sm.modified()) {
        (Ok(ct), Ok(st)) => ct >= st,
        _ => false,
    }
}

/// Detect or load a cached subject mask using `u2netp.onnx` (falling back to CV only if model missing).
pub fn detect_subject_mask_json(
    cache_dir: &Path,
    image_path: &Path,
    model_path: Option<&Path>,
    force_redetect: bool,
) -> Result<Value, String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create mask cache dir: {e}"))?;
    let cache_path = mask_cache_path(cache_dir, image_path);
    let source_img = image::open(image_path)
        .map_err(|e| format!("Failed to open '{}': {e}", image_path.display()))?;

    let cached = if !force_redetect && is_cache_fresh(&cache_path, image_path) {
        image::open(&cache_path).ok().map(|i| i.to_luma8())
    } else {
        None
    };

    let (mask, method) = match cached {
        Some(m) => {
            let has_bi = model_path
                .and_then(|p| p.parent())
                .map(|d| crate::ai_seg::birefnet_model_path(d).is_file())
                .unwrap_or(false);
            (
                m,
                if has_bi {
                    "birefnet"
                } else if model_path.is_some() {
                    "onnx"
                } else {
                    "cv"
                },
            )
        }
        None => {
            let (m, meth) = detect_best_subject_mask(&source_img, model_path);
            if meth != "cv" {
                let _ = m.save_with_format(&cache_path, ImageFormat::Png);
            }
            (m, meth)
        }
    };

    let cov = mask_coverage(&mask);
    Ok(json!({
        "ok": true,
        "path": image_path.to_string_lossy(),
        "mask_path": cache_path.to_string_lossy(),
        "method": method,
        "edited": false,
        "coverage": cov,
        "mask_data_url": encode_mask_data_url(&mask)?,
        "overlay_data_url": encode_composited_overlay_data_url(&source_img, &mask)?,
    }))
}

/// Persist user-edited subject mask PNG data URL into the versioned hashed cache.
pub fn save_subject_mask_edits_json(
    cache_dir: &Path,
    image_path: &Path,
    mask_data_url: &str,
    feather_px: u32,
) -> Result<Value, String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create mask cache dir: {e}"))?;
    let source_img = image::open(image_path)
        .map_err(|e| format!("Failed to open '{}': {e}", image_path.display()))?;
    let png_bytes = crate::draw::decode_png_data_url(mask_data_url)?;
    let raw_mask = image::load_from_memory(&png_bytes)
        .map_err(|e| format!("Failed to decode edited mask PNG: {e}"))?
        .to_luma8();
    let mask = apply_feather(&raw_mask, feather_px);
    let cache_path = mask_cache_path(cache_dir, image_path);
    mask.save_with_format(&cache_path, ImageFormat::Png)
        .map_err(|e| format!("Failed to save edited mask '{}': {e}", cache_path.display()))?;
    let cov = mask_coverage(&mask);
    Ok(json!({
        "ok": true,
        "path": image_path.to_string_lossy(),
        "mask_path": cache_path.to_string_lossy(),
        "method": "onnx",
        "edited": true,
        "coverage": cov,
        "mask_data_url": encode_mask_data_url(&mask)?,
        "overlay_data_url": encode_composited_overlay_data_url(&source_img, &mask)?,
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
    fn detects_centered_subject_fallback() {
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

    #[test]
    fn runs_real_u2netp_onnx_when_present() {
        let model = Path::new("../runtime/models/u2netp.onnx");
        if !model.is_file() {
            return;
        }
        let mut img = RgbaImage::from_pixel(128, 128, Rgba([210, 210, 210, 255]));
        for y in 32..96 {
            for x in 40..88 {
                img.put_pixel(x, y, Rgba([20, 40, 200, 255]));
            }
        }
        let mask = detect_subject_mask_onnx(&DynamicImage::ImageRgba8(img), model).unwrap();
        assert_eq!(mask.dimensions(), (128, 128));
        assert!(mask.get_pixel(64, 64)[0] > 128);
        assert!(mask.get_pixel(4, 4)[0] < 128);
    }

    #[test]
    fn feather_softens_hard_edge() {
        let mut mask = GrayImage::from_pixel(32, 32, Luma([0]));
        for y in 8..24 {
            for x in 8..24 {
                mask.put_pixel(x, y, Luma([255]));
            }
        }
        let feathered = apply_feather(&mask, 2);
        let edge_val = feathered.get_pixel(7, 15)[0];
        assert!(edge_val > 0 && edge_val < 255, "expected soft edge, got {edge_val}");
        assert!(feathered.get_pixel(15, 15)[0] > 200);
    }
}
