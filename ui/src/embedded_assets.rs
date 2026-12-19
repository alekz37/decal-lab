//! Embedded runtime assets so a single downloaded `forza-painter-ui.exe`
//! works out of the box with zero Python and zero extra downloads.

use forza_painter_core::paths::AppPaths;
use forza_painter_core::presets::SettingProfile;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub const EMBEDDED_ENGINE_EXE: &[u8] = include_bytes!("../../bin/forza-painter-engine.exe");
pub const EMBEDDED_U2NETP_ONNX: &[u8] = include_bytes!("../../runtime/models/u2netp.onnx");

pub const EMBEDDED_PRESETS: &[(&str, &str)] = &[
    (
        "1. Draft - fast composition preview.ini",
        include_str!("../../config/settings/1. Draft - fast composition preview.ini"),
    ),
    (
        "2. Compact - conserve layers.ini",
        include_str!("../../config/settings/2. Compact - conserve layers.ini"),
    ),
    (
        "3. Balanced - recommended default.ini",
        include_str!("../../config/settings/3. Balanced - recommended default.ini"),
    ),
    (
        "4. High - crisp final export.ini",
        include_str!("../../config/settings/4. High - crisp final export.ini"),
    ),
    (
        "5. Ultra - fine detail and edges.ini",
        include_str!("../../config/settings/5. Ultra - fine detail and edges.ini"),
    ),
    (
        "6. Master - sequential max quality.ini",
        include_str!("../../config/settings/6. Master - sequential max quality.ini"),
    ),
];

fn parse_ini_str(raw: &str) -> HashMap<String, String> {
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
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
    map
}

fn label_from_filename(name: &str) -> String {
    let stem = name.strip_suffix(".ini").unwrap_or(name);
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
    stripped.replace(" - ", " / ")
}

/// Load bundled presets from disk if available, otherwise fall back to the embedded copies.
pub fn load_bundled_presets(paths: &AppPaths) -> Vec<SettingProfile> {
    let on_disk = forza_painter_core::presets::load_all_settings(
        &paths.settings_dir(),
        &paths.user_settings_dir(),
    );
    if !on_disk.is_empty() {
        return on_disk;
    }

    let mut out = Vec::with_capacity(EMBEDDED_PRESETS.len());
    for (idx, (filename, content)) in EMBEDDED_PRESETS.iter().enumerate() {
        let values = parse_ini_str(content);
        let description = values.get("description").cloned().unwrap_or_default();
        out.push(SettingProfile {
            index: idx + 1,
            source: "bundled".to_string(),
            path: paths.settings_dir().join(filename),
            label: format!("{}. {}", idx + 1, label_from_filename(filename)),
            description,
            values,
        });
    }
    out.extend(forza_painter_core::presets::load_all_settings(
        &PathBuf::from("__nonexistent__"),
        &paths.user_settings_dir(),
    ));
    out
}

/// Return the path to `forza-painter-engine.exe`, extracting the embedded binary
/// into `%LOCALAPPDATA%\ForzaPainterFH6\bin\` if it is not already present beside the app.
pub fn ensure_engine_exe(paths: &AppPaths) -> PathBuf {
    let local = paths.engine_exe();
    if local.is_file() {
        return local;
    }

    let extracted = paths.data_root.join("bin").join("forza-painter-engine.exe");
    let up_to_date = fs::metadata(&extracted)
        .map(|m| m.len() == EMBEDDED_ENGINE_EXE.len() as u64)
        .unwrap_or(false);
    if !up_to_date {
        if let Some(parent) = extracted.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = extracted.with_extension(format!("exe.{}.tmp", std::process::id()));
        if fs::write(&tmp, EMBEDDED_ENGINE_EXE).is_ok() {
            let _ = fs::rename(&tmp, &extracted);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
    extracted
}

/// Return the path to `u2netp.onnx`, extracting the embedded model into
/// `%LOCALAPPDATA%\ForzaPainterFH6\runtime\models\` if not already present.
pub fn ensure_u2netp_model(paths: &AppPaths) -> PathBuf {
    let local = paths
        .resource_root
        .join("runtime")
        .join("models")
        .join("u2netp.onnx");
    if local.is_file() {
        return local;
    }

    let extracted = paths
        .data_root
        .join("runtime")
        .join("models")
        .join("u2netp.onnx");
    let up_to_date = fs::metadata(&extracted)
        .map(|m| m.len() == EMBEDDED_U2NETP_ONNX.len() as u64)
        .unwrap_or(false);
    if !up_to_date {
        if let Some(parent) = extracted.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = extracted.with_extension(format!("onnx.{}.tmp", std::process::id()));
        if fs::write(&tmp, EMBEDDED_U2NETP_ONNX).is_ok() {
            let _ = fs::rename(&tmp, &extracted);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
    extracted
}
