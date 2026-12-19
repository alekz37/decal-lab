//! INI preset discovery, parsing, and atomic saving (parity with `src/generator_backend.py`).

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static INI_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct SettingProfile {
    pub index: usize,
    pub source: String,
    pub path: PathBuf,
    pub label: String,
    pub description: String,
    pub values: HashMap<String, String>,
}

impl SettingProfile {
    pub fn to_json_value(&self) -> Value {
        json!({
            "label": self.label,
            "description": self.description,
            "values": self.values,
            "source": self.source,
            "path": self.path.to_string_lossy(),
        })
    }
}

/// Parse key=value INI file ignoring comments and empty lines.
pub fn parse_ini(path: &Path) -> Result<HashMap<String, String>, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read INI '{}': {e}", path.display()))?;
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || trimmed.starts_with('[')
        {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                map.insert(key.to_string(), v.trim().to_string());
            }
        }
    }
    Ok(map)
}

/// Format a human-friendly label from a preset filename (`3. Balanced - recommended default.ini`).
fn label_from_stem(stem: &str, source: &str) -> String {
    let stripped = if let Some(dot) = stem.find('.') {
        let prefix = &stem[..dot];
        if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_alphanumeric()) {
            stem[dot + 1..].trim()
        } else {
            stem
        }
    } else {
        stem
    };
    let clean = stripped.replace(" - ", " / ");
    if source == "user" {
        format!("User / {clean}")
    } else {
        clean
    }
}

/// Discover all `.ini` profiles in `bundled_dir` (ignoring `_*.ini`).
pub fn load_settings(bundled_dir: &Path) -> Vec<SettingProfile> {
    load_dir(bundled_dir, "bundled", 1)
}

/// Discover bundled `.ini` profiles followed by user `.ini` profiles.
pub fn load_all_settings(bundled_dir: &Path, user_dir: &Path) -> Vec<SettingProfile> {
    let mut out = load_dir(bundled_dir, "bundled", 1);
    let same_dir = match (fs::canonicalize(bundled_dir), fs::canonicalize(user_dir)) {
        (Ok(a), Ok(b)) => a == b,
        _ => bundled_dir == user_dir,
    };
    if !same_dir {
        let start_idx = out.len() + 1;
        out.extend(load_dir(user_dir, "user", start_idx));
    }
    out
}

fn load_dir(dir: &Path, source: &str, start_index: usize) -> Vec<SettingProfile> {
    let mut entries: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .map(|e| e.eq_ignore_ascii_case("ini"))
                        .unwrap_or(false)
                    && !p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.starts_with('_'))
                        .unwrap_or(false)
            })
            .collect(),
        Err(_) => return Vec::new(),
    };
    entries.sort();

    let mut out = Vec::with_capacity(entries.len());
    for (offset, path) in entries.into_iter().enumerate() {
        let index = start_index + offset;
        let values = parse_ini(&path).unwrap_or_default();
        let description = values.get("description").cloned().unwrap_or_default();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("preset");
        let label = format!("{}. {}", index, label_from_stem(stem, source));
        out.push(SettingProfile {
            index,
            source: source.to_string(),
            path,
            label,
            description,
            values,
        });
    }
    out
}

/// Atomically write an INI profile to disk.
pub fn write_ini_atomic(path: &Path, values: &HashMap<String, String>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    let mut keys: Vec<&String> = values.keys().collect();
    keys.sort();
    let mut body = String::new();
    for k in keys {
        let clean_k = k.trim().replace(['\r', '\n', '='], "");
        if clean_k.is_empty() {
            continue;
        }
        let clean_v = values[k].replace(['\r', '\n'], " ");
        body.push_str(&clean_k);
        body.push_str(" = ");
        body.push_str(&clean_v);
        body.push('\n');
    }
    let seq = INI_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("ini.{}.{}.tmp", std::process::id(), seq));
    fs::write(&tmp, body).map_err(|e| format!("Failed to write temp INI: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize INI '{}': {e}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_roundtrips_ini() {
        let dir = std::env::temp_dir().join("fp_core_ini_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("1. Draft - fast.ini");
        let mut map = HashMap::new();
        map.insert("stopAt".to_string(), "800".to_string());
        map.insert("description".to_string(), "Fast preset".to_string());
        write_ini_atomic(&p, &map).unwrap();

        let loaded = load_settings(&dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].values.get("stopAt").map(String::as_str), Some("800"));
        assert_eq!(loaded[0].description, "Fast preset");
        let deduped = load_all_settings(&dir, &dir);
        assert_eq!(deduped.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
