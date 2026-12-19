//! Native Rust Text-to-Vinyl script classification, layout, and boundary mask helpers.
//!
//! Parity with `src/text/mandarin_chars.py`, `src/text/layer_masks.py`, and `src/text/presets.py`.

use serde::Serialize;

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
        } else if ch.is_ascii_alphabetic() {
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
    }
}
