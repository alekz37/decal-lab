//! Native Rust Text-to-Vinyl script classification, layout, and boundary mask helpers.
//!
//! Parity with `src/text/mandarin_chars.py`, `src/text/layer_masks.py`, and `src/text/presets.py`.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::{ImageBuffer, Rgba, RgbaImage};
use serde::Serialize;
use serde_json::json;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

pub const MASK_ROLE_BOUNDARY: &str = "boundary";

pub fn is_hangul_char(ch: char) -> bool {
    let cp = ch as u32;
    (0xAC00..=0xD7A3).contains(&cp)
        || (0x1100..=0x11FF).contains(&cp)
        || (0x3130..=0x318F).contains(&cp)
}

pub fn is_cjk_char(ch: char) -> bool {
    let cp = ch as u32;
    (0x4E00..=0x9FFF).contains(&cp)
        || (0x3400..=0x4DBF).contains(&cp)
        || (0x3040..=0x309F).contains(&cp)
        || (0x30A0..=0x30FF).contains(&cp)
}

pub fn is_rtl_char(ch: char) -> bool {
    let cp = ch as u32;
    (0x0590..=0x08FF).contains(&cp)
        || (0xFB1D..=0xFDFF).contains(&cp)
        || (0xFE70..=0xFEFF).contains(&cp)
}

pub fn detect_text_scripts(text: &str) -> Vec<&'static str> {
    let mut has_latin = false;
    let mut has_cjk = false;
    let mut has_hangul = false;
    let mut has_rtl = false;
    for ch in text.chars() {
        if is_hangul_char(ch) {
            has_hangul = true;
        } else if is_cjk_char(ch) {
            has_cjk = true;
        } else if is_rtl_char(ch) {
            has_rtl = true;
        } else if ch.is_alphabetic() {
            has_latin = true;
        }
    }
    let mut out = Vec::new();
    if has_latin {
        out.push("latin");
    }
    if has_cjk {
        out.push("cjk");
    }
    if has_hangul {
        out.push("hangul");
    }
    if has_rtl {
        out.push("rtl");
    }
    out
}

pub fn unique_chars(text: &str) -> Vec<char> {
    let mut seen = Vec::new();
    for ch in text.chars() {
        if !ch.is_whitespace() && !seen.contains(&ch) {
            seen.push(ch);
        }
    }
    seen
}

/// Compute the 4 boundary mask center specs `(cx, cy, w, h)` for FH6 cropped vinyl groups.
/// Parity with `src/text/layer_masks.py::boundary_mask_center_specs`.
pub fn boundary_mask_center_specs(crop_w: f64, crop_h: f64) -> [(f64, f64, f64, f64); 4] {
    let w = crop_w.max(1.0).floor() as i64;
    let h = crop_h.max(1.0).floor() as i64;
    let qw = w.div_euclid(4) as f64;
    let qh = h.div_euclid(4) as f64;
    let hw = w.div_euclid(2) as f64;
    let hh = h.div_euclid(2) as f64;
    [
        // Left
        (-qw, hh, hw, h as f64 * 1.5),
        // Right
        (w as f64 + qw, hh, hw, h as f64 * 1.5),
        // Top
        (hw, -qh, (w + w) as f64, hh),
        // Bottom
        (hw, h as f64 + qh, (w + w) as f64, hh),
    ]
}

#[derive(Clone, Debug, Serialize)]
pub struct TextLayerEstimate {
    pub chars: usize,
    pub estimated_layers: usize,
    pub over_fh6_limit: bool,
}

pub fn estimate_text_layers(text: &str, layers_per_glyph: usize) -> TextLayerEstimate {
    let chars = text.chars().filter(|c| !c.is_whitespace()).count();
    let per = layers_per_glyph.max(1);
    let est = chars.saturating_mul(per);
    TextLayerEstimate {
        chars,
        estimated_layers: est,
        over_fh6_limit: est > 3000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_multilingual_scripts_and_masks() {
        assert_eq!(detect_text_scripts("Hello"), vec!["latin"]);
        assert_eq!(detect_text_scripts("日本語"), vec!["cjk"]);
        assert_eq!(detect_text_scripts("한글"), vec!["hangul"]);
        assert_eq!(detect_text_scripts("مرحبا"), vec!["rtl"]);
        assert_eq!(unique_chars("a b a c"), vec!['a', 'b', 'c']);
        assert_eq!(boundary_mask_center_specs(200.0, 100.0).len(), 4);
        assert!(!estimate_text_layers("FH6", 12).over_fh6_limit);
        assert!(!random_benchmark_text("universal", 1).is_empty());
        assert!(!random_benchmark_text("japanese", 0).is_empty());
        assert!(!random_benchmark_text("chinese", 0).is_empty());
        assert!(!random_benchmark_text("korean", 0).is_empty());
    }
}

const UNIVERSAL_BENCHMARKS: &[&str] = &[
    "F0RZ4-P41N73R",
    "AgMm8@",
    "8U1L7 Phr0M 73H 9R0uNd up!",
    "Built from the ground-up!",
];

const JAPANESE_BENCHMARKS: &[&str] = &[
    "森カリオペ",
    "小鳥遊キアラ",
    "一伊那尓栖",
    "ワトソン・アメリア",
    "オーロ・クロニー",
    "ハコス・ベールズ",
    "ゼロから構築しました！",
];

const CHINESE_BENCHMARKS: &[&str] = &[
    "我的作物长势良好，灌溉是未来的发展方向。",
    "从零开始打造！",
];

const KOREAN_BENCHMARKS: &[&str] = &[
    "홀로라이브 시계 소녀가 최고예요.",
    "처음부터 새로 만들었어요！",
];

/// Return a benchmark sample string for the given script id (`universal`, `japanese`, `chinese`, `korean`).
pub fn random_benchmark_text(script: &str, seed: u64) -> &'static str {
    let pool = match script.trim().to_ascii_lowercase().as_str() {
        "japanese" | "ja" => JAPANESE_BENCHMARKS,
        "chinese" | "zh" => CHINESE_BENCHMARKS,
        "korean" | "ko" => KOREAN_BENCHMARKS,
        _ => UNIVERSAL_BENCHMARKS,
    };
    if pool.is_empty() {
        return "TEST";
    }
    pool[(seed as usize) % pool.len()]
}

fn find_default_system_font(script: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
        let fonts_dir = PathBuf::from(win_dir).join("Fonts");
        let candidates: &[&str] = match script.trim().to_ascii_lowercase().as_str() {
            "japanese" | "ja" => &["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc", "arial.ttf", "segoeui.ttf"],
            "chinese" | "zh" => &["msyh.ttc", "simhei.ttf", "simsun.ttc", "arial.ttf", "segoeui.ttf"],
            "korean" | "ko" => &["malgun.ttf", "gulim.ttc", "arial.ttf", "segoeui.ttf"],
            _ => &["arialbd.ttf", "arial.ttf", "segoeui.ttf", "impact.ttf", "calibrib.ttf"],
        };
        for name in candidates {
            let p = fonts_dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Check whether a font file covers all non-whitespace glyphs in `text`.
pub fn check_font_coverage(text: &str, font_path: &Path) -> Result<(bool, Vec<char>), String> {
    let bytes = fs::read(font_path)
        .map_err(|e| format!("Failed to read font '{}': {e}", font_path.display()))?;
    let font = FontRef::try_from_slice(&bytes)
        .map_err(|e| format!("Failed to parse font '{}': {e}", font_path.display()))?;
    let mut missing = Vec::new();
    for ch in unique_chars(text) {
        if font.glyph_id(ch).0 == 0 {
            missing.push(ch);
        }
    }
    Ok((missing.is_empty(), missing))
}

/// Rasterize `text` into an RGBA image using `ab_glyph`.
pub fn render_text_to_rgba(
    text: &str,
    font_path: Option<&Path>,
    script: &str,
    font_size: f32,
    color: [u8; 4],
) -> Result<RgbaImage, String> {
    let resolved = font_path
        .filter(|p| !p.as_os_str().is_empty() && p.is_file())
        .map(Path::to_path_buf)
        .or_else(|| find_default_system_font(script))
        .ok_or_else(|| "No readable TTF/OTF font found. Select a font file first.".to_string())?;

    let bytes = fs::read(&resolved)
        .map_err(|e| format!("Failed to read font '{}': {e}", resolved.display()))?;
    let font = FontRef::try_from_slice(&bytes)
        .map_err(|e| format!("Failed to parse font '{}': {e}", resolved.display()))?;

    if !font_size.is_finite() {
        return Err("Font size must be finite".to_string());
    }
    let eff_size = font_size.clamp(12.0, 256.0);
    let px_scale = PxScale::from(eff_size);
    let scaled = font.as_scaled(px_scale);
    let line_height = (scaled.ascent() - scaled.descent() + scaled.line_gap()).max(eff_size);

    let lines: Vec<&str> = if text.is_empty() {
        vec![" "]
    } else {
        text.lines().collect()
    };

    let mut max_w: f32 = 1.0;
    for line in &lines {
        let mut w = 0.0f32;
        let mut prev = None;
        for ch in line.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                w += scaled.kern(p, gid);
            }
            w += scaled.h_advance(gid);
            prev = Some(gid);
        }
        if w > max_w {
            max_w = w;
        }
    }

    let pad = (eff_size * 0.35).ceil().max(12.0);
    let img_w = (max_w + pad * 2.0).ceil().clamp(64.0, 2048.0) as u32;
    let img_h = (line_height * lines.len() as f32 + pad * 2.0)
        .ceil()
        .clamp(48.0, 1024.0) as u32;

    let mut img: RgbaImage = ImageBuffer::from_pixel(img_w, img_h, Rgba([0, 0, 0, 0]));
    let [cr, cg, cb, ca] = color;

    for (line_idx, line) in lines.iter().enumerate() {
        let mut caret_x = pad;
        let baseline_y = pad + scaled.ascent() + line_idx as f32 * line_height;
        let mut prev = None;
        for ch in line.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                caret_x += scaled.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(px_scale, ab_glyph::point(caret_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px = bounds.min.x as i32 + gx as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px >= 0 && py >= 0 && (px as u32) < img_w && (py as u32) < img_h {
                        let a = ((cov * ca as f32).round()).clamp(0.0, 255.0) as u8;
                        if a > 0 {
                            let dst = img.get_pixel_mut(px as u32, py as u32);
                            let out_a = a.max(dst[3]);
                            dst[0] = cr;
                            dst[1] = cg;
                            dst[2] = cb;
                            dst[3] = out_a;
                        }
                    }
                });
            }
            caret_x += scaled.h_advance(gid);
            prev = Some(gid);
        }
    }

    Ok(img)
}

/// Encode an `RgbaImage` as a PNG `data:image/png;base64,...` URL.
pub fn encode_rgba_data_url(img: &RgbaImage) -> Result<String, String> {
    let mut png_bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .map_err(|e| format!("Failed to encode PNG preview: {e}"))?;
    Ok(format!("data:image/png;base64,{}", B64.encode(png_bytes)))
}

/// Render `text` to a PNG data URL for the Text Studio live preview.
pub fn render_text_png_data_url(
    text: &str,
    font_path: Option<&Path>,
    script: &str,
    font_size: f32,
    color: [u8; 4],
) -> Result<String, String> {
    let img = render_text_to_rgba(text, font_path, script, font_size, color)?;
    encode_rgba_data_url(&img)
}

/// Generate a geometry JSON file from rendered text by merging horizontal scanline runs
/// into rectangle primitives (`type: 1`). Returns `(output_path, shape_count, preview_data_url)`.
pub fn generate_text_geometry_json(
    text: &str,
    font_path: Option<&Path>,
    script: &str,
    color: [u8; 4],
    out_path: &Path,
) -> Result<(PathBuf, usize, String), String> {
    let img = render_text_to_rgba(text, font_path, script, 72.0, color)?;
    let (w, h) = img.dimensions();
    let preview_data_url = encode_rgba_data_url(&img)?;

    let mut shapes = Vec::new();
    shapes.push(json!({
        "type": 1,
        "data": [0, 0, w, h],
        "color": [0, 0, 0, 0],
    }));
    let [cr, cg, cb, ca] = color;
    let alpha_threshold = 96u8;

    for y in 0..h {
        let mut x = 0u32;
        while x < w {
            if img.get_pixel(x, y)[3] >= alpha_threshold {
                let start_x = x;
                while x < w && img.get_pixel(x, y)[3] >= alpha_threshold {
                    x += 1;
                }
                shapes.push(json!({
                    "type": 1,
                    "data": [
                        (start_x + x) as f64 * 0.5,
                        y as f64 + 0.5,
                        (x - start_x) as f64,
                        1.0
                    ],
                    "color": [cr, cg, cb, ca],
                }));
            } else {
                x += 1;
            }
        }
    }

    let count = shapes.len();
    let payload = json!({
        "format": "decal_lab_text_geometry",
        "text": text,
        "script": script,
        "width": w,
        "height": h,
        "count": count,
        "shapes": shapes,
    });

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
        }
    }
    let json_text = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed to serialize text JSON: {e}"))?;
    fs::write(out_path, json_text)
        .map_err(|e| format!("Failed to write text JSON '{}': {e}", out_path.display()))?;
    Ok((out_path.to_path_buf(), count, preview_data_url))
}
