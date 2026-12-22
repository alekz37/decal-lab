//! Geometry JSON normalization and standard cropping (parity with `src/geometry_json.py` & `src/crop_tools.py`).

use serde::Serialize;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_GEOMETRY_SHAPES: usize = 50_000;
pub const MAX_IMAGE_DIMENSION: u32 = 16_384;
const FH6_TEMPLATES: &[u32] = &[100, 200, 500, 1000, 1500, 2000, 3000];

static CROP_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeType {
    Rectangle = 1,
    RotatedRectangle = 2,
    RotatedTriangle = 4,
    RotatedEllipse = 16,
    HalfCircle = 32,
    RightTriangle = 64,
    QuarterCircle = 65,
    ConcaveCorner = 66,
    QuarterArc = 67,
    RadialGradient = 68,
    LinearGradient = 69,
}

impl ShapeType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            1 => Some(Self::Rectangle),
            2 => Some(Self::RotatedRectangle),
            4 => Some(Self::RotatedTriangle),
            16 => Some(Self::RotatedEllipse),
            32 => Some(Self::HalfCircle),
            64 => Some(Self::RightTriangle),
            65 => Some(Self::QuarterCircle),
            66 => Some(Self::ConcaveCorner),
            67 => Some(Self::QuarterArc),
            68 => Some(Self::RadialGradient),
            69 => Some(Self::LinearGradient),
            _ => None,
        }
    }

    pub fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::Number(n) => n.as_f64().and_then(|f| {
                if f.is_finite() && f.fract() == 0.0 {
                    Self::from_i32(f as i32)
                } else {
                    None
                }
            }),
            Value::String(s) => {
                let key = s
                    .trim()
                    .to_ascii_lowercase()
                    .replace('-', "_")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let undersc = key.replace(' ', "_");
                match undersc.as_str() {
                    "1" | "rect" | "rectangle" | "box" => Some(Self::Rectangle),
                    "2" | "rotatedrect" | "rotated_rect" | "rotatedrectangle"
                    | "rotated_rectangle" => Some(Self::RotatedRectangle),
                    "4" | "triangle" | "rotatedtriangle" | "rotated_triangle" => {
                        Some(Self::RotatedTriangle)
                    }
                    "16" | "ellipse" | "ellipsis" | "rotatedellipse" | "rotated_ellipse"
                    | "rotated_ellipsis" => Some(Self::RotatedEllipse),
                    "32" | "semicircle" | "semi_circle" | "halfcircle" | "half_circle" => {
                        Some(Self::HalfCircle)
                    }
                    "64" | "righttriangle" | "right_triangle" => Some(Self::RightTriangle),
                    "65" | "quartercircle" | "quarter_circle" => Some(Self::QuarterCircle),
                    "66" | "concavecorner" | "concave_corner" | "spandrel" => {
                        Some(Self::ConcaveCorner)
                    }
                    "67" | "quarterarc" | "quarter_arc" | "arc" => Some(Self::QuarterArc),
                    "68" | "radialgradient" | "radial_gradient" => Some(Self::RadialGradient),
                    "69" | "lineargradient" | "linear_gradient" => Some(Self::LinearGradient),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

pub fn recommend_fh6_template(total_layers: usize) -> Option<u32> {
    FH6_TEMPLATES
        .iter()
        .copied()
        .find(|&cap| total_layers <= cap as usize)
}

fn pick<'a>(map: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| map.get(*k))
}

fn val_to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn clamp_byte(v: f64) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

fn extract_shapes(payload: &Value) -> Vec<&Value> {
    match payload {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(map) => {
            for key in ["shapes", "Shapes", "geometry", "Geometry", "items", "Items"] {
                if let Some(val) = map.get(key) {
                    match val {
                        Value::Array(arr) => return arr.iter().collect(),
                        Value::Object(sub) => {
                            if sub.contains_key("shapes") || sub.contains_key("Shapes") {
                                return extract_shapes(val);
                            }
                            if sub.keys().all(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_digit())) {
                                let mut items: Vec<(u64, &Value)> = sub
                                    .iter()
                                    .filter_map(|(k, v)| k.parse::<u64>().ok().map(|i| (i, v)))
                                    .collect();
                                items.sort_by_key(|(i, _)| *i);
                                return items.into_iter().map(|(_, v)| v).collect();
                            }
                        }
                        _ => {}
                    }
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn normalize_data(shape: &Map<String, Value>, shape_type: ShapeType) -> Option<Vec<Value>> {
    let values: Vec<Option<&Value>> = match pick(shape, &["data", "Data"]) {
        Some(Value::Object(data)) => vec![
            pick(data, &["x", "X", "cx", "centerX", "center_x"]),
            pick(data, &["y", "Y", "cy", "centerY", "center_y"]),
            pick(data, &["w", "W", "width", "Width", "rx", "radiusX", "radius_x"]),
            pick(data, &["h", "H", "height", "Height", "ry", "radiusY", "radius_y"]),
            pick(data, &["rot", "Rot", "rotation", "Rotation", "angle", "Angle", "theta", "Theta"]),
            pick(data, &["skew", "Skew"]),
        ],
        Some(Value::Array(arr)) => arr.iter().map(Some).collect(),
        _ => vec![
            pick(shape, &["x", "X", "cx", "centerX", "center_x"]),
            pick(shape, &["y", "Y", "cy", "centerY", "center_y"]),
            pick(shape, &["w", "W", "width", "Width", "rx", "radiusX", "radius_x"]),
            pick(shape, &["h", "H", "height", "Height", "ry", "radiusY", "radius_y"]),
            pick(shape, &["rot", "Rot", "rotation", "Rotation", "angle", "Angle", "theta", "Theta"]),
            pick(shape, &["skew", "Skew"]),
        ],
    };

    if values.len() < 4 {
        return None;
    }
    let x = val_to_f64(values[0]?)?;
    let y = val_to_f64(values[1]?)?;
    let w = val_to_f64(values[2]?)?;
    let h = val_to_f64(values[3]?)?;
    let rot = values.get(4).and_then(|o| *o).and_then(val_to_f64).unwrap_or(0.0);
    let skew = values.get(5).and_then(|o| *o).and_then(val_to_f64).unwrap_or(0.0);

    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() && rot.is_finite() && skew.is_finite()) {
        return None;
    }

    if shape_type == ShapeType::Rectangle {
        return Some(vec![
            json!(x.round() as i64),
            json!(y.round() as i64),
            json!(w.max(0.0)),
            json!(h.max(0.0)),
        ]);
    }
    let rot_norm = (rot.round() as i64).rem_euclid(360);
    let mut out = vec![
        json!(x.round() as i64),
        json!(y.round() as i64),
        json!(w.max(1.0)),
        json!(h.max(1.0)),
        json!(rot_norm),
    ];
    if !matches!(shape_type, ShapeType::RotatedEllipse | ShapeType::RadialGradient)
        && skew.abs() >= 1e-4
    {
        let sk = (skew.clamp(-2.0, 2.0) * 10000.0).round() / 10000.0;
        out.push(json!(sk));
    }
    Some(out)
}

fn normalize_color(value: Option<&Value>) -> Option<[u8; 4]> {
    let raw: Vec<&Value> = match value? {
        Value::Object(m) => {
            let r = pick(m, &["r", "R", "red", "Red"])?;
            let g = pick(m, &["g", "G", "green", "Green"])?;
            let b = pick(m, &["b", "B", "blue", "Blue"])?;
            let a = pick(m, &["a", "A", "alpha", "Alpha"]);
            match a {
                Some(av) => vec![r, g, b, av],
                None => vec![r, g, b],
            }
        }
        Value::Array(arr) => arr.iter().collect(),
        _ => return None,
    };
    if raw.len() < 3 {
        return None;
    }
    let mut nums = [0.0f64, 0.0, 0.0, 255.0];
    let mut has_unit_float = false;
    for i in 0..raw.len().min(4) {
        let f = val_to_f64(raw[i])?;
        if !f.is_finite() {
            return None;
        }
        if raw[i].is_f64() && f.fract().abs() > 1e-12 {
            has_unit_float = true;
        }
        nums[i] = f;
    }
    let used_len = raw.len().min(4);
    if has_unit_float && nums[..used_len].iter().all(|&v| (0.0..=1.0).contains(&v)) {
        for n in &mut nums[..used_len] {
            *n *= 255.0;
        }
    }
    Some([
        clamp_byte(nums[0]),
        clamp_byte(nums[1]),
        clamp_byte(nums[2]),
        clamp_byte(nums[3]),
    ])
}

fn normalize_shape(val: &Value) -> Option<Value> {
    let map = val.as_object()?;
    let shape_type = ShapeType::from_value(pick(
        map,
        &["type", "Type", "shapeType", "ShapeType", "primitive", "Primitive"],
    )?)?;
    let data = normalize_data(map, shape_type)?;
    let color = normalize_color(pick(
        map,
        &["color", "Color", "colour", "Colour", "rgba", "RGBA"],
    ))?;
    let score = pick(map, &["score", "Score"]).cloned().unwrap_or_else(|| json!(0));
    Some(json!({
        "type": shape_type as i32,
        "data": data,
        "color": color,
        "score": score,
    }))
}

fn looks_like_background(shape: &Value) -> bool {
    let Some(t) = shape.get("type").and_then(Value::as_i64) else {
        return false;
    };
    if t != ShapeType::Rectangle as i64 {
        return false;
    }
    let Some(data) = shape.get("data").and_then(Value::as_array) else {
        return false;
    };
    if data.len() != 4 {
        return false;
    }
    let x = data[0].as_f64().unwrap_or(1.0);
    let y = data[1].as_f64().unwrap_or(1.0);
    let w = data[2].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0);
    let h = data[3].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0);
    x == 0.0 && y == 0.0 && w > 0.0 && h > 0.0
}

fn infer_size(payload: &Value, shapes: &[Value]) -> (u32, u32) {
    if let Value::Object(map) = payload {
        let w = pick(map, &["width", "Width", "imageWidth", "image_width"]).and_then(val_to_f64);
        let h = pick(map, &["height", "Height", "imageHeight", "image_height"]).and_then(val_to_f64);
        if let (Some(wv), Some(hv)) = (w, h) {
            if wv.is_finite() && hv.is_finite() && wv > 0.0 && hv > 0.0 {
                return (wv.round().max(1.0) as u32, hv.round().max(1.0) as u32);
            }
        }
    }
    let mut max_x = 1i64;
    let mut max_y = 1i64;
    for s in shapes {
        if let Some(data) = s.get("data").and_then(Value::as_array) {
            if data.len() >= 4 {
                let x = data[0].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0).abs() as i64;
                let y = data[1].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0).abs() as i64;
                let w = data[2].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0).abs() as i64;
                let h = data[3].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0).abs() as i64;
                max_x = max_x.max(x.saturating_add(w));
                max_y = max_y.max(y.saturating_add(h));
            }
        }
    }
    let clamped_x = max_x.clamp(1, u32::MAX as i64) as u32;
    let clamped_y = max_y.clamp(1, u32::MAX as i64) as u32;
    (clamped_x, clamped_y)
}

pub fn normalize_geometry_payload(payload: &Value) -> Result<Value, String> {
    let raw_shapes = extract_shapes(payload);
    if raw_shapes.is_empty() {
        return Err("geometry JSON does not contain shapes".to_string());
    }
    if raw_shapes.len() > MAX_GEOMETRY_SHAPES + 1 {
        return Err(format!(
            "geometry JSON exceeds maximum shape count ({} > {})",
            raw_shapes.len(),
            MAX_GEOMETRY_SHAPES + 1
        ));
    }
    let normalized: Vec<Value> = raw_shapes.into_iter().filter_map(normalize_shape).collect();
    if normalized.is_empty() {
        return Err("geometry JSON does not contain supported shapes".to_string());
    }

    let (background, drawables) = if looks_like_background(&normalized[0]) {
        let bg = normalized[0].clone();
        let bg_w = bg["data"][2].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0);
        let bg_h = bg["data"][3].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0);
        if bg_w > MAX_IMAGE_DIMENSION as f64 || bg_h > MAX_IMAGE_DIMENSION as f64 {
            return Err(format!(
                "geometry canvas dimensions exceed maximum ({bg_w}x{bg_h} > {MAX_IMAGE_DIMENSION})"
            ));
        }
        (bg, normalized[1..].to_vec())
    } else {
        let (w, h) = infer_size(payload, &normalized);
        if w > MAX_IMAGE_DIMENSION || h > MAX_IMAGE_DIMENSION {
            return Err(format!(
                "geometry canvas dimensions exceed maximum ({w}x{h} > {MAX_IMAGE_DIMENSION})"
            ));
        }
        (
            json!({
                "type": ShapeType::Rectangle as i32,
                "data": [0, 0, w, h],
                "color": [0, 0, 0, 0],
                "score": 0,
            }),
            normalized,
        )
    };

    let mut out = Vec::with_capacity(drawables.len() + 1);
    out.push(background);
    out.extend(drawables);
    Ok(json!({ "shapes": out }))
}

pub fn load_normalized_geometry(path: &Path) -> Result<Value, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read geometry JSON '{}': {e}", path.display()))?;
    let payload: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid JSON in '{}': {e}", path.display()))?;
    normalize_geometry_payload(&payload)
}

pub fn drawable_shape_count(path: &Path) -> usize {
    let Ok(data) = load_normalized_geometry(path) else {
        return 0;
    };
    let Some(shapes) = data.get("shapes").and_then(Value::as_array) else {
        return 0;
    };
    shapes
        .iter()
        .skip(1)
        .filter(|s| {
            let alpha_ok = s
                .get("color")
                .and_then(Value::as_array)
                .map(|c| c.len() != 4 || c[3].as_i64().unwrap_or(255) > 0)
                .unwrap_or(false);
            let type_ok = s
                .get("type")
                .and_then(Value::as_i64)
                .and_then(|t| ShapeType::from_i32(t as i32))
                .is_some();
            alpha_ok && type_ok
        })
        .count()
}

fn shape_aabb(shape_type: i32, data: &[f64]) -> (f64, f64, f64, f64) {
    let x = data.first().copied().unwrap_or(0.0);
    let y = data.get(1).copied().unwrap_or(0.0);
    let w = data.get(2).copied().unwrap_or(0.0).abs();
    let h = data.get(3).copied().unwrap_or(0.0).abs();
    let rot_deg = data.get(4).copied().unwrap_or(0.0);
    let skew = data.get(5).copied().unwrap_or(0.0);

    if shape_type == ShapeType::RotatedEllipse as i32 {
        // Semi-axes are (h, w) with angle (-90 + rot_deg) in FH6 / OpenCV ellipse convention.
        let rx = h.max(0.5);
        let ry = w.max(0.5);
        let theta = (-90.0 + rot_deg).to_radians();
        let (cos_t, sin_t) = (theta.cos(), theta.sin());
        let half_x = (rx * cos_t).hypot(ry * sin_t);
        let half_y = (rx * sin_t).hypot(ry * cos_t);
        return (x - half_x, y - half_y, x + half_x, y + half_y);
    }

    if shape_type == ShapeType::Rectangle as i32 {
        let half_x = w * 0.5;
        let half_y = h * 0.5;
        return (x - half_x, y - half_y, x + half_x, y + half_y);
    }

    // Generic rotated + skewed rectangle bound around center (x, y).
    let hw = w * 0.5;
    let hh = h * 0.5;
    let theta = rot_deg.to_radians();
    let (cos_t, sin_t) = (theta.cos(), theta.sin());
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for lx in [-hw, hw] {
        for ly in [-hh, hh] {
            let sx = lx + skew * ly;
            let sy = ly;
            let wx = x + sx * cos_t - sy * sin_t;
            let wy = y + sx * sin_t + sy * cos_t;
            min_x = min_x.min(wx);
            min_y = min_y.min(wy);
            max_x = max_x.max(wx);
            max_y = max_y.max(wy);
        }
    }
    (min_x, min_y, max_x, max_y)
}

fn intersects_crop(aabb: (f64, f64, f64, f64), crop_w: u32, crop_h: u32, mode: &str) -> bool {
    let (min_x, min_y, max_x, max_y) = aabb;
    if mode == "inside_only" {
        return min_x >= 0.0 && min_y >= 0.0 && max_x <= crop_w as f64 && max_y <= crop_h as f64;
    }
    max_x >= 0.0 && min_x <= crop_w as f64 && max_y >= 0.0 && min_y <= crop_h as f64
}

#[derive(Clone, Debug, Serialize)]
pub struct CropJsonResult {
    pub output_path: PathBuf,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub before_layers: usize,
    pub after_layers: usize,
    pub removed_layers: usize,
    pub background_layers: usize,
    pub boundary_mask_layers: usize,
    pub total_fh6_layers: usize,
    pub recommended_template: Option<u32>,
}

fn unique_crop_path(src: &Path, cw: u32, ch: u32) -> PathBuf {
    let parent = src.parent().unwrap_or_else(|| Path::new("."));
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("cropped");
    let first = parent.join(format!("{stem}_crop_{cw}x{ch}.json"));
    if !first.exists() {
        return first;
    }
    let mut idx = 2u32;
    loop {
        let candidate = parent.join(format!("{stem}_crop_{cw}x{ch}_{idx}.json"));
        if !candidate.exists() {
            return candidate;
        }
        idx += 1;
    }
}

pub fn crop_geometry_json_file(
    source_path: &Path,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    mode: &str,
    output_path: Option<&Path>,
) -> Result<CropJsonResult, String> {
    let norm = load_normalized_geometry(source_path)?;
    let shapes = norm
        .get("shapes")
        .and_then(Value::as_array)
        .ok_or_else(|| "Normalized geometry missing shapes".to_string())?;
    if shapes.is_empty() {
        return Err("Geometry JSON has no shapes".to_string());
    }

    let bg = &shapes[0];
    let max_w = bg["data"][2].as_f64().filter(|v| v.is_finite()).unwrap_or(1.0).round().max(1.0) as u32;
    let max_h = bg["data"][3].as_f64().filter(|v| v.is_finite()).unwrap_or(1.0).round().max(1.0) as u32;
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) {
        return Err("Crop coordinates must be finite numbers".to_string());
    }
    let cx = x.round().clamp(0.0, (max_w.saturating_sub(1)) as f64) as u32;
    let cy = y.round().clamp(0.0, (max_h.saturating_sub(1)) as f64) as u32;
    let cw = w.round().clamp(1.0, (max_w - cx) as f64) as u32;
    let ch = h.round().clamp(1.0, (max_h - cy) as f64) as u32;

    let eff_mode = if mode == "inside_only" {
        "inside_only"
    } else {
        "mask_edge"
    };

    let bg_color = bg
        .get("color")
        .cloned()
        .unwrap_or_else(|| json!([0, 0, 0, 0]));
    let bg_alpha = bg_color
        .as_array()
        .and_then(|a| a.get(3))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let background_layers = usize::from(bg_alpha > 0);

    let mut out_shapes = Vec::with_capacity(shapes.len() + 4);
    out_shapes.push(json!({
        "type": ShapeType::Rectangle as i32,
        "data": [0, 0, cw, ch],
        "color": bg_color,
        "score": 0,
    }));

    let drawables = &shapes[1..];
    let mut before_layers = 0usize;
    for s in drawables {
        if let Some(color) = s.get("color").and_then(Value::as_array) {
            if color.len() == 4 && color[3].as_i64().unwrap_or(255) <= 0 {
                continue;
            }
        }
        before_layers += 1;
        let st = s.get("type").and_then(Value::as_i64).unwrap_or(0) as i32;
        let Some(data_arr) = s.get("data").and_then(Value::as_array) else {
            continue;
        };
        let mut vals: Vec<f64> = data_arr
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        if vals.len() < 4 {
            continue;
        }
        vals[0] = (vals[0] - cx as f64).round();
        vals[1] = (vals[1] - cy as f64).round();
        if intersects_crop(shape_aabb(st, &vals), cw, ch, eff_mode) {
            let mut cloned = s.clone();
            if let Some(obj) = cloned.as_object_mut() {
                obj.insert("data".to_string(), json!(vals));
            }
            out_shapes.push(cloned);
        }
    }
    let after_layers = out_shapes.len() - 1;
    let removed_layers = before_layers.saturating_sub(after_layers);

    // Matches `src/crop_tools.py`: standard (non-typecode) JSON does not inject black mask
    // rectangles into `shapes`; it counts the 4 FH6 boundary masks toward `total_fh6_layers`.
    let boundary_mask_layers = 4usize;

    let out_path = output_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| unique_crop_path(source_path, cw, ch));
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create output dir '{}': {e}", parent.display()))?;
    }
    let seq = CROP_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = out_path.with_extension(format!("json.{}.{}.tmp", std::process::id(), seq));
    let payload = json!({ "shapes": out_shapes });
    let text = serde_json::to_string(&payload)
        .map_err(|e| format!("Failed to serialize cropped JSON: {e}"))?;
    fs::write(&tmp, text).map_err(|e| format!("Failed to write temp JSON: {e}"))?;
    fs::rename(&tmp, &out_path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize '{}': {e}", out_path.display())
    })?;

    let total_fh6_layers = after_layers + background_layers + boundary_mask_layers;
    let name = out_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("cropped.json")
        .to_string();

    Ok(CropJsonResult {
        output_path: out_path,
        name,
        width: cw,
        height: ch,
        before_layers,
        after_layers,
        removed_layers,
        background_layers,
        boundary_mask_layers,
        total_fh6_layers,
        recommended_template: recommend_fh6_template(total_fh6_layers),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_aliases_and_unit_colors() {
        let payload = json!({
            "width": 200,
            "height": 100,
            "shapes": [
                {"type": "rotated_ellipse", "data": [100, 50, 20, 10, 390], "color": [1.0, 0.5, 0.0, 1.0]}
            ]
        });
        let norm = normalize_geometry_payload(&payload).unwrap();
        let shapes = norm["shapes"].as_array().unwrap();
        assert_eq!(shapes.len(), 2);
        assert_eq!(shapes[1]["type"].as_i64(), Some(16));
        assert_eq!(shapes[1]["data"][4].as_i64(), Some(30));
        assert_eq!(shapes[1]["color"], json!([255, 128, 0, 255]));
    }

    #[test]
    fn crops_geometry_in_both_modes() {
        let dir = std::env::temp_dir().join(format!("fp_geom_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("vinyl.json");
        let payload = json!({
            "shapes": [
                {"type": 1, "data": [0, 0, 100, 100], "color": [10, 10, 10, 255], "score": 0},
                {"type": 1, "data": [25, 25, 10, 10], "color": [255, 0, 0, 255], "score": 1},
                {"type": 1, "data": [10, 10, 20, 20], "color": [0, 255, 0, 255], "score": 1},
                {"type": 1, "data": [85, 85, 10, 10], "color": [0, 0, 255, 255], "score": 1},
                {"type": 1, "data": [30, 30, 10, 10], "color": [255, 255, 255, 0], "score": 1}
            ]
        });
        fs::write(&src, serde_json::to_string(&payload).unwrap()).unwrap();
        assert_eq!(drawable_shape_count(&src), 3);

        let inside = crop_geometry_json_file(&src, 10.0, 10.0, 50.0, 50.0, "inside_only", None).unwrap();
        assert_eq!(inside.before_layers, 3);
        assert_eq!(inside.after_layers, 1);
        assert_eq!(inside.boundary_mask_layers, 4);
        assert_eq!(inside.total_fh6_layers, 6);
        assert_eq!(inside.recommended_template, Some(100));

        let masked = crop_geometry_json_file(&src, 10.0, 10.0, 50.0, 50.0, "mask_edge", None).unwrap();
        assert_eq!(masked.after_layers, 2);
        assert_eq!(masked.boundary_mask_layers, 4);
        assert_eq!(masked.total_fh6_layers, 7);
        let saved: Value = serde_json::from_str(&fs::read_to_string(&masked.output_path).unwrap()).unwrap();
        assert_eq!(saved["shapes"].as_array().unwrap().len(), 3); // 1 bg + 2 drawables, no injected black rects
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotated_ellipse_aabb_uses_fh6_convention() {
        // At rot_deg = 0, theta = -90 deg, so rx=h lies vertically and ry=w lies horizontally.
        let (min_x, min_y, max_x, max_y) = shape_aabb(ShapeType::RotatedEllipse as i32, &[100.0, 100.0, 10.0, 30.0, 0.0]);
        assert!((min_x - 90.0).abs() < 1e-6);
        assert!((max_x - 110.0).abs() < 1e-6);
        assert!((min_y - 70.0).abs() < 1e-6);
        assert!((max_y - 130.0).abs() < 1e-6);
    }
}
