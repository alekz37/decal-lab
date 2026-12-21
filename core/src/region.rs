//! Region Painter state, checkpoint management, and region crop compositing.
//!
//! Parity with `src/region_painter/state_manager.py` and `src/region_painter/image_processor.py`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegionCheckpoint {
    pub index: usize,
    pub label: String,
    pub json_path: PathBuf,
    pub preview_path: Option<PathBuf>,
    pub layer_count: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RegionWorkflowState {
    pub image_path: Option<PathBuf>,
    pub current_json_path: Option<PathBuf>,
    pub first_pass_done: bool,
    pub checkpoints: Vec<RegionCheckpoint>,
}

impl RegionWorkflowState {
    pub fn set_image(&mut self, path: PathBuf) {
        self.image_path = Some(path);
        self.current_json_path = None;
        self.first_pass_done = false;
        self.checkpoints.clear();
    }

    pub fn push_checkpoint(&mut self, label: String, json_path: PathBuf, preview_path: Option<PathBuf>, layer_count: usize) {
        let index = self.checkpoints.len();
        self.current_json_path = Some(json_path.clone());
        self.first_pass_done = true;
        self.checkpoints.push(RegionCheckpoint {
            index,
            label,
            json_path,
            preview_path,
            layer_count,
        });
    }

    pub fn restore_checkpoint(&mut self, index: usize) -> Result<&RegionCheckpoint, String> {
        if index >= self.checkpoints.len() {
            return Err(format!("Checkpoint index {index} out of range"));
        }
        self.checkpoints.truncate(index + 1);
        let cp = self.checkpoints.last().unwrap();
        self.current_json_path = Some(cp.json_path.clone());
        Ok(cp)
    }

    pub fn to_json_value(&self) -> Value {
        json!({
            "image_path": self.image_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "current_json_path": self.current_json_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "is_first_pass_done": self.first_pass_done,
            "checkpoints": self.checkpoints,
        })
    }
}

/// Crop a normalized region `[x, y, w, h]` (in `0.0..=1.0`) from `image_path` into `out_path`.
pub fn crop_normalized_region(
    image_path: &Path,
    nx: f32,
    ny: f32,
    nw: f32,
    nh: f32,
    out_path: &Path,
) -> Result<(u32, u32, u32, u32), String> {
    let img = image::open(image_path)
        .map_err(|e| format!("Failed to open '{}': {e}", image_path.display()))?;
    let (iw, ih) = (img.width().max(1), img.height().max(1));
    let cx = ((nx.clamp(0.0, 1.0) * iw as f32).round() as u32).min(iw - 1);
    let cy = ((ny.clamp(0.0, 1.0) * ih as f32).round() as u32).min(ih - 1);
    let cw = ((nw.clamp(0.0, 1.0) * iw as f32).round() as u32).max(1).min(iw - cx);
    let ch = ((nh.clamp(0.0, 1.0) * ih as f32).round() as u32).max(1).min(ih - cy);
    let cropped = img.crop_imm(cx, cy, cw, ch);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    cropped
        .save_with_format(out_path, image::ImageFormat::Png)
        .map_err(|e| format!("Failed to save region crop: {e}"))?;
    Ok((cx, cy, cw, ch))
}

/// Compute normalized bounding box `(nx, ny, nw, nh)` of a polygon in `0.0..=1.0`.
pub fn polygon_normalized_bbox(points: &[[f32; 2]]) -> Option<(f32, f32, f32, f32)> {
    if points.len() < 3 {
        return None;
    }
    let mut min_x = 1.0f32;
    let mut min_y = 1.0f32;
    let mut max_x = 0.0f32;
    let mut max_y = 0.0f32;
    for &[x, y] in points {
        let cx = x.clamp(0.0, 1.0);
        let cy = y.clamp(0.0, 1.0);
        min_x = min_x.min(cx);
        min_y = min_y.min(cy);
        max_x = max_x.max(cx);
        max_y = max_y.max(cy);
    }
    let w = (max_x - min_x).max(0.01);
    let h = (max_y - min_y).max(0.01);
    Some((min_x, min_y, w.min(1.0 - min_x), h.min(1.0 - min_y)))
}

/// Merge shapes generated from a cropped region back into the base full-image geometry JSON.
/// Translates each shape's `(x, y)` coordinates by `(crop_x, crop_y)` and updates layer totals.
pub fn merge_region_shapes_into_json(
    base_json: &Path,
    region_json: &Path,
    crop_box: (u32, u32, u32, u32),
    out_json: &Path,
) -> Result<usize, String> {
    let base_raw = fs::read_to_string(base_json)
        .map_err(|e| format!("Failed to read base JSON '{}': {e}", base_json.display()))?;
    let region_raw = fs::read_to_string(region_json)
        .map_err(|e| format!("Failed to read region JSON '{}': {e}", region_json.display()))?;

    let mut base_val: Value = serde_json::from_str(&base_raw)
        .map_err(|e| format!("Invalid base JSON: {e}"))?;
    let region_val: Value = serde_json::from_str(&region_raw)
        .map_err(|e| format!("Invalid region JSON: {e}"))?;

    let region_shapes = region_val
        .get("shapes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let (cx, cy, _, _) = crop_box;
    let dx = cx as f64;
    let dy = cy as f64;

    let mut translated: Vec<Value> = Vec::with_capacity(region_shapes.len());
    for mut s in region_shapes {
        let stype = s.get("type").and_then(Value::as_i64).unwrap_or(0);
        if let Some(data) = s.get_mut("data").and_then(Value::as_array_mut) {
            match stype {
                1 | 2 | 16 | 32 | 64 | 65 | 66 | 67 | 68 | 69 => {
                    if let Some(v) = data.get(0).and_then(Value::as_f64) {
                        data[0] = json!(v + dx);
                    }
                    if let Some(v) = data.get(1).and_then(Value::as_f64) {
                        data[1] = json!(v + dy);
                    }
                    if stype == 1 {
                        if let Some(v) = data.get(2).and_then(Value::as_f64) {
                            data[2] = json!(v + dx);
                        }
                        if let Some(v) = data.get(3).and_then(Value::as_f64) {
                            data[3] = json!(v + dy);
                        }
                    }
                }
                4 => {
                    for i in [0, 2, 4] {
                        if let Some(v) = data.get(i).and_then(Value::as_f64) {
                            data[i] = json!(v + dx);
                        }
                    }
                    for i in [1, 3, 5] {
                        if let Some(v) = data.get(i).and_then(Value::as_f64) {
                            data[i] = json!(v + dy);
                        }
                    }
                }
                _ => {
                    if let Some(v) = data.get(0).and_then(Value::as_f64) {
                        data[0] = json!(v + dx);
                    }
                    if let Some(v) = data.get(1).and_then(Value::as_f64) {
                        data[1] = json!(v + dy);
                    }
                }
            }
        }
        translated.push(s);
    }

    let total_count = if let Some(arr) = base_val.get_mut("shapes").and_then(Value::as_array_mut) {
        arr.extend(translated);
        arr.len()
    } else {
        let count = translated.len();
        if let Some(obj) = base_val.as_object_mut() {
            obj.insert("shapes".to_string(), Value::Array(translated));
        }
        count
    };

    if let Some(parent) = out_json.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(&base_val)
        .map_err(|e| format!("Failed to serialize merged JSON: {e}"))?;
    fs::write(out_json, text)
        .map_err(|e| format!("Failed to write merged JSON '{}': {e}", out_json.display()))?;
    Ok(total_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_and_restores_region_checkpoints() {
        let mut st = RegionWorkflowState::default();
        st.set_image(PathBuf::from("car.png"));
        assert!(!st.first_pass_done);
        st.push_checkpoint("Pass 1".into(), PathBuf::from("p1.json"), None, 500);
        st.push_checkpoint("Pass 2".into(), PathBuf::from("p2.json"), None, 800);
        st.push_checkpoint("Pass 3".into(), PathBuf::from("p3.json"), None, 1100);
        let cp = st.restore_checkpoint(1).unwrap();
        assert_eq!(cp.layer_count, 800);
        assert_eq!(st.checkpoints.len(), 2);
        assert!(st.restore_checkpoint(5).is_err());
    }
}
