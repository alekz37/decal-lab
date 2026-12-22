//! Pure-Rust image preprocessing replacing OpenCV (`cv2`) dependencies:
//! - `luma_band`: CIELAB luminance quantization (24 levels, 0.82/0.18 blend, 1.06 contrast)
//! - `crop_image_file`: non-destructive clamped crop

use image::GenericImageView;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_tmp_path(out: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    out.with_extension(format!("png.{}.{}.tmp", std::process::id(), seq))
}

fn srgb_to_linear(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        let v = v.max(0.0);
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        let c = c.max(0.0);
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn lab_f(t: f32) -> f32 {
    const D: f32 = 6.0 / 29.0;
    if t > D * D * D {
        t.cbrt()
    } else {
        t / (3.0 * D * D) + 4.0 / 29.0
    }
}

fn lab_f_inv(t: f32) -> f32 {
    const D: f32 = 6.0 / 29.0;
    if t > D {
        t * t * t
    } else {
        3.0 * D * D * (t - 4.0 / 29.0)
    }
}

fn rgb_to_lab(r: u8, g: u8, b: u8) -> [f32; 3] {
    let lr = srgb_to_linear(r);
    let lg = srgb_to_linear(g);
    let lb = srgb_to_linear(b);
    let x = (0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / 0.95047;
    let y = 0.2126729 * lr + 0.7151522 * lg + 0.0721750 * lb;
    let z = (0.0193339 * lr + 0.1191920 * lg + 0.9503041 * lb) / 1.08883;
    let fx = lab_f(x);
    let fy = lab_f(y);
    let fz = lab_f(z);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn lab_to_rgb(l: f32, a: f32, b: f32) -> [u8; 3] {
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let x = 0.95047 * lab_f_inv(fx);
    let y = lab_f_inv(fy);
    let z = 1.08883 * lab_f_inv(fz);
    let lr = 3.2404542 * x - 1.5371385 * y - 0.4985314 * z;
    let lg = -0.9692660 * x + 1.8760108 * y + 0.0415560 * z;
    let lb = 0.0556434 * x - 0.2040259 * y + 1.0572252 * z;
    [linear_to_srgb(lr), linear_to_srgb(lg), linear_to_srgb(lb)]
}

/// Apply luminance banding preprocessing matching `src/preprocess/luma.py` without OpenCV.
pub fn luma_band(image_path: &Path, output_path: Option<&Path>) -> Result<PathBuf, String> {
    let img = image::open(image_path)
        .map_err(|e| format!("Failed to read '{}': {e}", image_path.display()))?;
    let mut rgba = img.to_rgba8();
    const LEVELS: f32 = 24.0;
    const STEP: f32 = 256.0 / LEVELS;
    for px in rgba.pixels_mut() {
        let [l_star, a, b] = rgb_to_lab(px[0], px[1], px[2]);
        let lum = (l_star * 2.55).clamp(0.0, 255.0);
        let lq = (lum / STEP).floor() * STEP + STEP * 0.5;
        let l_out = ((lq * 0.82 + lum * 0.18 - 128.0) * 1.06 + 128.0).clamp(0.0, 255.0);
        let rgb = lab_to_rgb(l_out / 2.55, a, b);
        px[0] = rgb[0];
        px[1] = rgb[1];
        px[2] = rgb[2];
    }

    let out = match output_path {
        Some(p) => p.to_path_buf(),
        None => {
            let parent = image_path.parent().unwrap_or_else(|| Path::new("."));
            let stem = image_path.file_stem().and_then(|s| s.to_str()).unwrap_or("img");
            parent
                .join(".preprocessed")
                .join(format!("{stem}.luma_band.png"))
        }
    };
    if let Some(p) = out.parent() {
        fs::create_dir_all(p).map_err(|e| format!("Failed to create dir: {e}"))?;
    }
    let tmp = unique_tmp_path(&out);
    rgba.save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Failed to save temp PNG: {e}")
        })?;
    fs::rename(&tmp, &out).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize '{}': {e}", out.display())
    })?;
    Ok(out)
}

/// Non-destructive clamped image crop saved beside the source image.
pub fn crop_image_file(
    image_path: &Path,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<PathBuf, String> {
    let img = image::open(image_path)
        .map_err(|e| format!("Failed to open '{}': {e}", image_path.display()))?;
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return Err("Image has zero dimensions".to_string());
    }
    let cx = x.min(iw - 1);
    let cy = y.min(ih - 1);
    let cw = w.max(1).min(iw - cx);
    let ch = h.max(1).min(ih - cy);
    let cropped = img.crop_imm(cx, cy, cw, ch);

    let parent = image_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = image_path.file_stem().and_then(|s| s.to_str()).unwrap_or("img");
    let out = parent.join(format!("{stem}.crop_{cx}_{cy}_{cw}_{ch}.png"));
    let tmp = unique_tmp_path(&out);
    cropped
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Failed to save cropped PNG: {e}")
        })?;
    fs::rename(&tmp, &out).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize '{}': {e}", out.display())
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_band_and_crop_work_without_opencv() {
        let dir = std::env::temp_dir().join("fp_core_preproc_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("sample.png");
        let mut img = image::RgbaImage::new(32, 32);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba([(x * 8) as u8, (y * 8) as u8, 128, 255]);
        }
        img.save(&src).unwrap();

        let banded = luma_band(&src, None).unwrap();
        assert!(banded.is_file());
        let cropped = crop_image_file(&src, 4, 4, 16, 12).unwrap();
        let c_img = image::open(&cropped).unwrap();
        assert_eq!(c_img.dimensions(), (16, 12));
        let _ = fs::remove_dir_all(&dir);
    }
}
