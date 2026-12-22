//! Workspace path naming and manifest helpers (parity with `src/asset_workspace.py`).

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Deterministic 8-hex-character hash (FNV-1a 64-bit truncated to 32-bit hex)
/// for stable workspace directory names without external hashing crates.
pub fn hash8(value: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in value.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:08x}", (h & 0xffff_ffff) as u32)
}

pub fn safe_stem(name: &str, limit: usize) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    let mut out = String::with_capacity(stem.len());
    let mut prev_bad = false;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            out.push(ch);
            prev_bad = false;
        } else if !prev_bad {
            out.push('_');
            prev_bad = true;
        }
    }
    let trimmed = out.trim_matches(|c| c == '.' || c == '_' || c == '-');
    let chosen = if trimmed.is_empty() { "asset" } else { trimmed };
    let cap = limit.max(8);
    if chosen.len() > cap {
        chosen[..cap].to_string()
    } else {
        chosen.to_string()
    }
}

pub fn image_workspace_id(source: &Path) -> String {
    let stem = safe_stem(
        source
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("image"),
        48,
    )
    .to_ascii_lowercase();
    let norm = source.to_string_lossy().to_ascii_lowercase();
    format!("{stem}__{}", hash8(&norm))
}

pub fn generator_json_output_base(output_root: &Path, source: &Path, preprocess_mode: Option<&str>) -> PathBuf {
    let id = image_workspace_id(source);
    let mode = preprocess_mode.unwrap_or("none").trim().to_ascii_lowercase();
    let suffix = if mode.is_empty() || mode == "none" {
        String::new()
    } else {
        format!(".{mode}")
    };
    output_root.join(id).join(format!("vinyl{suffix}"))
}

pub fn generator_live_preview_path(output_root: &Path, source: &Path) -> PathBuf {
    let id = image_workspace_id(source);
    output_root.join(id).join("preview.png")
}

pub fn write_manifest(dir: &Path, payload: &Value) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create workspace dir '{}': {e}", dir.display()))?;
    let path = dir.join("manifest.json");
    let text = serde_json::to_string_pretty(payload)
        .map_err(|e| format!("Failed to serialize manifest: {e}"))?;
    static MANIFEST_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = MANIFEST_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!("manifest.{}.{seq}.tmp.json", std::process::id()));
    fs::write(&tmp, text).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to write temp manifest: {e}")
    })?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize manifest '{}': {e}", path.display())
    })?;
    Ok(path)
}

pub fn read_manifest(dir: &Path) -> Option<Value> {
    let path = dir.join("manifest.json");
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn build_image_manifest(source: &Path, output_json: Option<&Path>) -> Value {
    json!({
        "kind": "image",
        "source_path": source.to_string_lossy(),
        "display_name": source.file_name().and_then(|s| s.to_str()).unwrap_or("image"),
        "output_json": output_json.map(|p| p.to_string_lossy().into_owned()),
    })
}

pub fn format_bytes(size: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let s = size as f64;
    if s >= GB {
        format!("{:.2} GB", s / GB)
    } else if s >= MB {
        format!("{:.2} MB", s / MB)
    } else if s >= KB {
        format!("{:.1} KB", s / KB)
    } else {
        format!("{size} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_stable_workspace_ids_and_formats_bytes() {
        let a = image_workspace_id(Path::new("C:/images/My Car!.png"));
        let b = image_workspace_id(Path::new("c:/images/my car!.png"));
        assert_eq!(a, b);
        assert!(a.starts_with("my_car__"));
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.00 MB");
    }
}
