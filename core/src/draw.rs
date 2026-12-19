//! Draw Studio PNG decoding and atomic saving (parity with `src/ui_bridge/draw_mixin.py`).

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const PNG_PREFIX: &str = "data:image/png;base64,";
const PNG_SIG: &[u8] = b"\x89PNG\r\n\x1a\n";

static DRAW_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn decode_png_data_url(data_url: &str) -> Result<Vec<u8>, String> {
    let raw = data_url.trim();
    let Some(b64_part) = raw.strip_prefix(PNG_PREFIX) else {
        return Err("Expected a PNG data URL (data:image/png;base64,...)".to_string());
    };
    if b64_part.is_empty() {
        return Err("Empty PNG payload".to_string());
    }
    let bytes = B64
        .decode(b64_part)
        .map_err(|e| format!("Invalid base64 PNG payload: {e}"))?;
    if !bytes.starts_with(PNG_SIG) {
        return Err("Invalid PNG image signature".to_string());
    }
    Ok(bytes)
}

pub fn sanitize_png_filename(filename: Option<&str>) -> String {
    let raw = filename.unwrap_or("").trim();
    if raw.is_empty() {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        return format!("drawing_{secs}.png");
    }
    let stem_raw = Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);
    let mut sanitized = String::with_capacity(stem_raw.len());
    let mut prev_bad = false;
    for ch in stem_raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
            sanitized.push(ch);
            prev_bad = false;
        } else if !prev_bad {
            sanitized.push('_');
            prev_bad = true;
        }
    }
    let trimmed = sanitized.trim_matches(|c| c == '.' || c == '_');
    let final_stem = if trimmed.is_empty() {
        "drawing"
    } else if trimmed.len() > 64 {
        &trimmed[..64]
    } else {
        trimmed
    };
    format!("{final_stem}.png")
}

pub fn unique_path(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let stem = candidate
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("drawing");
    let ext = candidate
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png");
    let mut counter = 2u32;
    loop {
        let next = dir.join(format!("{stem}_{counter}.{ext}"));
        if !next.exists() {
            return next;
        }
        counter += 1;
    }
}

pub fn save_drawing_png(
    drawings_dir: &Path,
    data_url: &str,
    filename: Option<&str>,
    explicit_path: Option<&Path>,
) -> Result<PathBuf, String> {
    let png_bytes = decode_png_data_url(data_url)?;
    let out_path = match explicit_path {
        Some(p) => {
            let mut target = p.to_path_buf();
            let is_png = target
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("png"))
                .unwrap_or(false);
            if !is_png {
                target.set_extension("png");
            }
            target
        }
        None => {
            let safe = sanitize_png_filename(filename);
            fs::create_dir_all(drawings_dir)
                .map_err(|e| format!("Failed to create drawings dir: {e}"))?;
            unique_path(drawings_dir, &safe)
        }
    };

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    let seq = DRAW_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = out_path.with_extension(format!("png.{}.{}.tmp", std::process::id(), seq));
    fs::write(&tmp, png_bytes).map_err(|e| format!("Failed to write temp PNG: {e}"))?;
    fs::rename(&tmp, &out_path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize '{}': {e}", out_path.display())
    })?;
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_filenames_and_saves_unique_png() {
        assert_eq!(sanitize_png_filename(Some("my cool/art!.png")), "art.png");
        assert_eq!(sanitize_png_filename(Some("///")), "drawing.png");
        assert!(sanitize_png_filename(None).starts_with("drawing_"));

        let mut payload = PNG_SIG.to_vec();
        payload.extend_from_slice(&[0u8; 8]);
        let url = format!("{PNG_PREFIX}{}", B64.encode(&payload));
        assert!(decode_png_data_url(&url).is_ok());
        assert!(decode_png_data_url("data:image/jpeg;base64,AA==").is_err());

        let dir = std::env::temp_dir().join(format!("fp_draw_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let p1 = save_drawing_png(&dir, &url, Some("sketch"), None).unwrap();
        let p2 = save_drawing_png(&dir, &url, Some("sketch"), None).unwrap();
        assert_ne!(p1, p2);
        assert!(p1.is_file() && p2.is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
