//! Native FH6 shape catalog & vinyl polygon resource lookup.
//!
//! Parity with `src/fh6_shape_catalog.py` and `src/fh6_vinyl_resources.py`.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct ShapeCatalogEntry {
    pub type_code: u32,
    pub shape_name: String,
    pub category: String,
    pub preview_style: String,
}

#[derive(Clone, Debug, Default)]
pub struct ShapeCatalog {
    pub entries: HashMap<u32, ShapeCatalogEntry>,
    pub by_name: HashMap<String, u32>,
}

impl ShapeCatalog {
    pub fn load_csv(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read catalog '{}': {e}", path.display()))?;
        let mut catalog = Self::default();
        for (idx, line) in raw.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || (idx == 0 && trimmed.to_ascii_lowercase().contains("type_code")) {
                continue;
            }
            let cols: Vec<&str> = trimmed.split(',').map(|c| c.trim().trim_matches('"')).collect();
            if cols.is_empty() {
                continue;
            }
            let code = if let Some(hex) = cols[0].strip_prefix("0x").or_else(|| cols[0].strip_prefix("0X")) {
                u32::from_str_radix(hex, 16).ok()
            } else {
                cols[0].parse::<u32>().ok()
            };
            let Some(type_code) = code else {
                continue;
            };
            let shape_name = cols.get(1).copied().unwrap_or("").to_string();
            let category = cols.get(2).copied().unwrap_or("").to_string();
            let preview_style = classify_preview_style(&shape_name, &category).to_string();
            if !shape_name.is_empty() {
                catalog.by_name.insert(shape_name.to_ascii_lowercase(), type_code);
            }
            catalog.entries.insert(
                type_code,
                ShapeCatalogEntry {
                    type_code,
                    shape_name,
                    category,
                    preview_style,
                },
            );
        }
        Ok(catalog)
    }

    pub fn is_known(&self, type_code: u32) -> bool {
        self.entries.contains_key(&type_code)
    }

    pub fn get_by_name(&self, name: &str) -> Option<u32> {
        self.by_name.get(&name.trim().to_ascii_lowercase()).copied()
    }
}

fn classify_preview_style(name: &str, category: &str) -> &'static str {
    let lower = format!("{name} {category}").to_ascii_lowercase();
    if lower.contains("gradient") {
        "gradient"
    } else if lower.contains("mask") {
        "mask"
    } else {
        "solid"
    }
}

/// Convert a numeric FH6 type code to its resource filename stem (parity with `type_code_to_resource`).
pub fn type_code_to_resource(type_code: u32) -> String {
    let lo = type_code & 0xFFFF;
    let hi = (type_code >> 16) & 0xFFFF;
    if hi != 0 {
        format!("{hi:04x}_{lo:04x}")
    } else {
        format!("{lo:04x}")
    }
}

/// Load vinyl polygon JSON from a loose `Vinyls/` resource directory.
pub fn load_vinyl_polygons_from_dir(vinyls_dir: &Path, type_code: u32) -> Option<Value> {
    let res = type_code_to_resource(type_code);
    let candidates: [PathBuf; 2] = [
        vinyls_dir.join(format!("{res}.json")),
        vinyls_dir.join(format!("{type_code}.json")),
    ];
    for p in candidates {
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                return Some(val);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_type_codes_and_loads_catalog_csv() {
        assert_eq!(type_code_to_resource(0x0065), "0065");
        assert_eq!(type_code_to_resource(0x0010_0065), "0010_0065");

        let dir = std::env::temp_dir().join(format!("fp_cat_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let csv = dir.join("catalog.csv");
        fs::write(&csv, "type_code,shape_name,category\n101,Square,Basic\n0x69,RadialGradient,Gradient\n").unwrap();
        let cat = ShapeCatalog::load_csv(&csv).unwrap();
        assert!(cat.is_known(101));
        assert_eq!(cat.get_by_name("square"), Some(101));
        assert_eq!(cat.entries.get(&105).unwrap().preview_style, "gradient");
        let _ = fs::remove_dir_all(&dir);
    }
}
