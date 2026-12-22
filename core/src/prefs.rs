//! Persistent UI preferences load/save (parity with `src/ui_preferences.py`).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub const SUPPORTED_UI_LANGUAGES: &[&str] = &["en", "pt-br", "zh", "zh-tw", "ko", "es", "it"];
pub const SUPPORTED_UI_GLASS_MODES: &[&str] = &["full", "eco"];
pub const SUPPORTED_UI_THEMES: &[&str] = &["glass", "oled"];
pub const SUPPORTED_GENERATOR_BACKENDS: &[&str] = &["auto", "opencl", "cuda"];

static PREF_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn default_true() -> bool {
    true
}

fn default_one() -> i32 {
    1
}

fn default_subject_detail_mode() -> String {
    "auto".to_string()
}

fn default_glass_mode() -> String {
    "full".to_string()
}

fn default_ui_theme() -> String {
    "glass".to_string()
}

fn default_generator_backend() -> String {
    "auto".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UiPreferences {
    pub first_run_complete: bool,
    #[serde(default = "default_true")]
    pub telemetry_compact: bool,
    #[serde(default = "default_true")]
    pub write_workspace_signature: bool,
    pub text_import_shape_notice_dismissed: bool,
    pub generator_gpu_device: String,
    #[serde(default = "default_generator_backend")]
    pub generator_backend: String,
    #[serde(default = "default_one")]
    pub generator_parallel_jobs: i32,
    pub subject_focus_enabled: bool,
    #[serde(default = "default_subject_detail_mode")]
    pub subject_detail_mode: String,
    pub ui_language: String,
    #[serde(default = "default_glass_mode")]
    pub ui_glass_mode: String,
    #[serde(default = "default_ui_theme")]
    pub ui_theme: String,
    pub window_width: Option<i32>,
    pub window_height: Option<i32>,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub window_maximized: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            first_run_complete: false,
            telemetry_compact: true,
            write_workspace_signature: true,
            text_import_shape_notice_dismissed: false,
            generator_gpu_device: String::new(),
            generator_backend: default_generator_backend(),
            generator_parallel_jobs: 1,
            subject_focus_enabled: false,
            subject_detail_mode: default_subject_detail_mode(),
            ui_language: String::new(),
            ui_glass_mode: default_glass_mode(),
            ui_theme: default_ui_theme(),
            window_width: None,
            window_height: None,
            window_x: None,
            window_y: None,
            window_maximized: false,
        }
    }
}

impl UiPreferences {
    pub fn sanitize(&mut self) {
        if self.generator_parallel_jobs < 1 {
            self.generator_parallel_jobs = 1;
        } else if self.generator_parallel_jobs > 64 {
            self.generator_parallel_jobs = 64;
        }
        let lang = self.ui_language.trim().to_ascii_lowercase();
        self.ui_language = if SUPPORTED_UI_LANGUAGES.contains(&lang.as_str()) {
            lang
        } else {
            String::new()
        };
        let glass = self.ui_glass_mode.trim().to_ascii_lowercase();
        self.ui_glass_mode = if SUPPORTED_UI_GLASS_MODES.contains(&glass.as_str()) {
            glass
        } else {
            "full".to_string()
        };
        let theme = self.ui_theme.trim().to_ascii_lowercase();
        self.ui_theme = if SUPPORTED_UI_THEMES.contains(&theme.as_str()) {
            theme
        } else {
            "glass".to_string()
        };
        let be = self.generator_backend.trim().to_ascii_lowercase();
        self.generator_backend = if SUPPORTED_GENERATOR_BACKENDS.contains(&be.as_str()) {
            be
        } else {
            "auto".to_string()
        };
        let sf_mode = self.subject_detail_mode.trim().to_ascii_lowercase();
        self.subject_detail_mode = if sf_mode == "manual" {
            "manual".to_string()
        } else {
            "auto".to_string()
        };
        if self.window_width.is_some_and(|v| v <= 0 || v > 16_384) {
            self.window_width = None;
        }
        if self.window_height.is_some_and(|v| v <= 0 || v > 16_384) {
            self.window_height = None;
        }
        if self.window_x.is_some_and(|v| !(-16_384..=16_384).contains(&v)) {
            self.window_x = None;
        }
        if self.window_y.is_some_and(|v| !(-16_384..=16_384).contains(&v)) {
            self.window_y = None;
        }
    }
}

pub fn load_ui_preferences(path: &Path) -> UiPreferences {
    let mut prefs = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<UiPreferences>(&raw).ok())
        .unwrap_or_default();
    prefs.sanitize();
    prefs
}

pub fn save_ui_preferences_atomic(path: &Path, prefs: &UiPreferences) -> Result<(), String> {
    let mut sanitized = prefs.clone();
    sanitized.sanitize();

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create prefs dir '{}': {e}", parent.display()))?;
        }
    }

    // Preserve any unknown fields already present on disk.
    let mut merged: Map<String, Value> = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();

    let serialized = serde_json::to_value(&sanitized)
        .map_err(|e| format!("Failed to serialize prefs: {e}"))?;
    if let Value::Object(obj) = serialized {
        for (k, v) in obj {
            merged.insert(k, v);
        }
    }

    let mut body = serde_json::to_string_pretty(&Value::Object(merged))
        .map_err(|e| format!("Failed to format prefs JSON: {e}"))?;
    body.push('\n');

    let seq = PREF_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ui_preferences");
    let tmp = path.with_file_name(format!("{stem}.{}.{}.tmp.json", std::process::id(), seq));
    fs::write(&tmp, body).map_err(|e| format!("Failed to write temp prefs: {e}"))?;
    let mut last_err = None;
    for attempt in 0..3 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 2 {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(format!(
        "Failed to finalize prefs '{}': {}",
        path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_invalid_values() {
        let mut p = UiPreferences {
            generator_parallel_jobs: 0,
            ui_language: "xx".to_string(),
            ui_glass_mode: "ultra".to_string(),
            ui_theme: "neon".to_string(),
            subject_detail_mode: "weird".to_string(),
            window_width: Some(-10),
            window_height: Some(0),
            ..Default::default()
        };
        p.sanitize();
        assert_eq!(p.generator_parallel_jobs, 1);
        assert_eq!(p.ui_language, "");
        assert_eq!(p.ui_glass_mode, "full");
        assert_eq!(p.ui_theme, "glass");
        assert_eq!(p.subject_detail_mode, "auto");
        assert_eq!(p.window_width, None);
        assert_eq!(p.window_height, None);
    }

    #[test]
    fn roundtrips_preserving_unknown_fields() {
        let dir = std::env::temp_dir().join(format!("fp_prefs_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ui_preferences.json");
        fs::write(&path, r#"{"custom_extra": 42, "ui_theme": "oled"}"#).unwrap();

        let mut prefs = load_ui_preferences(&path);
        assert_eq!(prefs.ui_theme, "oled");
        prefs.ui_glass_mode = "eco".to_string();
        save_ui_preferences_atomic(&path, &prefs).unwrap();

        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw.get("custom_extra").and_then(Value::as_i64), Some(42));
        assert_eq!(raw.get("ui_glass_mode").and_then(Value::as_str), Some("eco"));
        assert_eq!(raw.get("ui_theme").and_then(Value::as_str), Some("oled"));
        let _ = fs::remove_dir_all(&dir);
    }
}
