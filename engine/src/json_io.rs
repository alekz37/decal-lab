use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde::ser::SerializeSeq;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;

fn serialize_shape_data<S>(data: &Vec<f64>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let mut seq = serializer.serialize_seq(Some(data.len()))?;
    for &v in data {
        if !v.is_finite() {
            seq.serialize_element(&0)?;
        } else if (v - v.round()).abs() < 1e-6 {
            seq.serialize_element(&(v.round() as i64))?;
        } else {
            let rounded = (v * 1000.0).round() / 1000.0;
            seq.serialize_element(&rounded)?;
        }
    }
    seq.end()
}

fn deserialize_shape_data<'de, D>(deserializer: D) -> Result<Vec<f64>, D::Error>
where
    D: Deserializer<'de>,
{
    let vals = Vec::<f64>::deserialize(deserializer)?;
    Ok(vals)
}

fn serialize_finite_score<S>(score: &f64, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    if score.is_finite() {
        serializer.serialize_f64(*score)
    } else {
        serializer.serialize_f64(0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShapeRecord {
    #[serde(rename = "type")]
    pub shape_type: u8,
    #[serde(serialize_with = "serialize_shape_data", deserialize_with = "deserialize_shape_data")]
    pub data: Vec<f64>,
    pub color: [u8; 4],
    #[serde(default, serialize_with = "serialize_finite_score")]
    pub score: f64,
}

#[derive(Serialize)]
struct GeometryPayloadRef<'a> {
    shapes: &'a [ShapeRecord],
}

pub fn load_resume_shapes(path: &Path) -> Result<Vec<ShapeRecord>, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read resume JSON {}: {e}", path.display()))?;
    let val: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid resume JSON {}: {e}", path.display()))?;

    let arr = if let Some(a) = val.as_array() {
        a.clone()
    } else if let Some(obj) = val.as_object() {
        let mut found = None;
        for key in ["shapes", "Shapes", "geometry", "Geometry", "items", "Items"] {
            if let Some(v) = obj.get(key).and_then(|x| x.as_array()) {
                found = Some(v.clone());
                break;
            }
        }
        found.ok_or_else(|| format!("resume JSON {} missing shapes array", path.display()))?
    } else {
        return Err(format!("resume JSON {} has unexpected root type", path.display()));
    };

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let rec: ShapeRecord = serde_json::from_value(item)
            .map_err(|e| format!("invalid shape entry in {}: {e}", path.display()))?;
        out.push(rec);
    }
    if out.is_empty() {
        return Err(format!("resume JSON {} has no shapes", path.display()));
    }
    Ok(out)
}

pub(crate) fn replace_file_with_retry(
    tmp_path: &Path,
    dst_path: &Path,
    attempts: usize,
    delay_ms: u64,
) -> Result<(), String> {
    let mut last_err = String::new();
    for attempt in 0..attempts.max(1) {
        match fs::rename(tmp_path, dst_path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = e.to_string();
                if dst_path.exists() {
                    if fs::copy(tmp_path, dst_path).is_ok() {
                        let _ = fs::remove_file(tmp_path);
                        return Ok(());
                    }
                }
            }
        }
        if attempt + 1 < attempts {
            thread::sleep(Duration::from_millis(delay_ms));
        }
    }
    let _ = fs::remove_file(tmp_path);
    Err(last_err)
}

pub fn save_geometry_atomic(path: &Path, shapes: &[ShapeRecord]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create dir {}: {e}", parent.display()))?;
        }
    }
    let payload = GeometryPayloadRef { shapes };

    let tmp_name = format!(
        "{}.{}.tmp",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("output.json"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        let file = File::create(&tmp_path)
            .map_err(|e| format!("failed to create temp JSON {}: {e}", tmp_path.display()))?;
        let mut writer = BufWriter::with_capacity(64 * 1024, file);
        serde_json::to_writer(&mut writer, &payload)
            .map_err(|e| format!("failed to write geometry JSON: {e}"))?;
        writer
            .flush()
            .map_err(|e| format!("failed to flush temp JSON {}: {e}", tmp_path.display()))?;
    }
    replace_file_with_retry(&tmp_path, path, 12, 25)
        .map_err(|e| format!("failed to rename JSON {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_geometry_json() {
        let dir = std::env::temp_dir().join("fp_turbo_json_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("test.json");
        let shapes = vec![
            ShapeRecord {
                shape_type: 1,
                data: vec![0.0, 0.0, 100.0, 100.0],
                color: [10, 20, 30, 255],
                score: 0.1,
            },
            ShapeRecord {
                shape_type: 16,
                data: vec![50.0, 50.0, 20.0, 10.0, 45.0],
                color: [200, 100, 50, 180],
                score: -12.5,
            },
            ShapeRecord {
                shape_type: 64,
                data: vec![40.0, 60.0, 30.0, 24.0, 15.0, -0.325],
                color: [255, 180, 20, 220],
                score: -8.25,
            },
        ];
        save_geometry_atomic(&p, &shapes).unwrap();
        let loaded = load_resume_shapes(&p).unwrap();
        assert_eq!(loaded, shapes);
        let _ = fs::remove_dir_all(&dir);
    }
}
