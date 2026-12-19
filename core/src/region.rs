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
