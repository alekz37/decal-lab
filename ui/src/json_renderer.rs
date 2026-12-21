//! Canonical Forza Horizon 6 geometry JSON parser and sub-pixel float32 RGBA rasterizer.
//! Shared across Import inline preview, In-Game Preview modal, and Crop JSON modal so every
//! view displays the exact same shapes, angles, skew, gradients, and alpha blending.
//!
//! Equations mirror `src/region_painter/preview_renderer.py::_make_shape_alpha_f32` and
//! `shape_pixel_bbox` (Constitution Principle I: ellipse angle `(-90 + rot_deg)` with `(h, w)` axes).

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Shape};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct VinylShape {
    pub shape_type: u16,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rot_deg: f32,
    pub skew: f32,
}

#[derive(Clone, Debug)]
pub struct ParsedVinylJson {
    pub width: u32,
    pub height: u32,
    pub bg: [u8; 4],
    pub shapes: Vec<VinylShape>,
}

const FH6_TYPE_CODE_BASE: u64 = 0x10_0000;

fn is_typecode_payload(val: &Value) -> bool {
    if let Some(fmt) = val.get("format").and_then(Value::as_str) {
        let low = fmt.to_ascii_lowercase();
        if low == "typecode" || low.starts_with("fh6_typecode_json") {
            return true;
        }
    }
    if let Some(model) = val
        .get("source")
        .and_then(|s| s.get("type_model"))
        .and_then(Value::as_str)
    {
        if model.contains("uint16_at_layer_0x7A") {
            return true;
        }
    }
    let shapes = val
        .get("shapes")
        .and_then(Value::as_array)
        .or_else(|| val.as_array());
    if let Some(arr) = shapes {
        for sample in arr.iter().skip(1).take(6) {
            if let Some(obj) = sample.as_object() {
                if obj.contains_key("typecode")
                    || obj.contains_key("shape_id")
                    || obj.contains_key("type_word")
                    || obj.contains_key("typeWord")
                    || obj.contains_key("shape_word")
                    || obj.contains_key("shapeWord")
                    || obj.contains_key("font_shape")
                {
                    return true;
                }
                if let Some(t) = obj.get("type").and_then(Value::as_u64) {
                    if t >= FH6_TYPE_CODE_BASE {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn parse_color(val: Option<&Value>) -> [u8; 4] {
    let Some(arr) = val.and_then(Value::as_array) else {
        return [255, 255, 255, 255];
    };
    let r = arr.first().and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 255.0).round() as u8;
    let g = arr.get(1).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 255.0).round() as u8;
    let b = arr.get(2).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 255.0).round() as u8;
    let a = arr.get(3).and_then(Value::as_f64).unwrap_or(255.0).clamp(0.0, 255.0).round() as u8;
    [r, g, b, a]
}

fn parse_shape_object(obj: &Value) -> Option<VinylShape> {
    let raw_type = obj.get("type")?.as_u64()?;
    if raw_type >= FH6_TYPE_CODE_BASE || raw_type > u16::MAX as u64 {
        return None;
    }
    let shape_type = raw_type as u16;
    let data = obj.get("data")?.as_array()?;
    if data.len() < 4 {
        return None;
    }
    let [r, g, b, a] = parse_color(obj.get("color"));
    let x = data[0].as_f64()? as f32;
    let y = data[1].as_f64()? as f32;
    let w = data[2].as_f64()? as f32;
    let h = data[3].as_f64()? as f32;
    let rot_deg = data.get(4).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let skew = if shape_type == 68 || shape_type == 16 {
        0.0
    } else {
        data.get(5).and_then(Value::as_f64).unwrap_or(0.0) as f32
    };
    Some(VinylShape {
        shape_type,
        r,
        g,
        b,
        a,
        x,
        y,
        w,
        h,
        rot_deg,
        skew,
    })
}

/// Parse a standard FH6 geometry JSON file from disk.
/// Returns `None` for typecode payloads or invalid files so callers can fall back to RPC raster.
pub fn parse_vinyl_json_file(path: &Path) -> Option<ParsedVinylJson> {
    let raw = std::fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    parse_vinyl_json_value(&val)
}

pub fn parse_vinyl_json_value(val: &Value) -> Option<ParsedVinylJson> {
    if is_typecode_payload(val) {
        return None;
    }
    let arr = if let Some(a) = val.get("shapes").and_then(Value::as_array) {
        a
    } else {
        val.as_array()?
    };
    let bg_obj = arr.first()?;
    let bg_data = bg_obj.get("data").and_then(Value::as_array)?;
    if bg_data.len() < 4 {
        return None;
    }
    let width = bg_data[2].as_f64()?.round().clamp(1.0, 8192.0) as u32;
    let height = bg_data[3].as_f64()?.round().clamp(1.0, 8192.0) as u32;
    let bg = parse_color(bg_obj.get("color"));

    let mut shapes = Vec::with_capacity(arr.len().saturating_sub(1));
    for item in arr.iter().skip(1) {
        if let Some(sh) = parse_shape_object(item) {
            if sh.a > 0 {
                shapes.push(sh);
            }
        }
    }
    Some(ParsedVinylJson {
        width,
        height,
        bg,
        shapes,
    })
}

/// Parse the compact `mode: "vector"` payload returned by `get_ingame_preview_data`:
/// `[type, r, g, b, a, x, y, w, h, rot_deg?, skew?]`.
pub fn parse_vinyl_from_compact_payload(val: &Value) -> Option<ParsedVinylJson> {
    let width = val.get("width").and_then(Value::as_f64)?.round().clamp(1.0, 8192.0) as u32;
    let height = val.get("height").and_then(Value::as_f64)?.round().clamp(1.0, 8192.0) as u32;
    let bg = val
        .get("background")
        .map(|b| parse_color(Some(b)))
        .unwrap_or([0, 0, 0, 0]);
    let arr = val.get("shapes")?.as_array()?;
    let mut shapes = Vec::with_capacity(arr.len());
    for item in arr {
        if let Some(a) = item.as_array() {
            if a.len() < 9 {
                continue;
            }
            let shape_type = a[0].as_u64().unwrap_or(16) as u16;
            let r = a[1].as_f64().unwrap_or(255.0).clamp(0.0, 255.0).round() as u8;
            let g = a[2].as_f64().unwrap_or(255.0).clamp(0.0, 255.0).round() as u8;
            let b = a[3].as_f64().unwrap_or(255.0).clamp(0.0, 255.0).round() as u8;
            let alpha = a[4].as_f64().unwrap_or(255.0).clamp(0.0, 255.0).round() as u8;
            if alpha == 0 {
                continue;
            }
            let x = a[5].as_f64().unwrap_or(0.0) as f32;
            let y = a[6].as_f64().unwrap_or(0.0) as f32;
            let w = a[7].as_f64().unwrap_or(0.0) as f32;
            let h = a[8].as_f64().unwrap_or(0.0) as f32;
            let rot_deg = a.get(9).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let skew = if shape_type == 68 || shape_type == 16 {
                0.0
            } else {
                a.get(10).and_then(Value::as_f64).unwrap_or(0.0) as f32
            };
            shapes.push(VinylShape {
                shape_type,
                r,
                g,
                b,
                a: alpha,
                x,
                y,
                w,
                h,
                rot_deg,
                skew,
            });
        } else if let Some(sh) = parse_shape_object(item) {
            if sh.a > 0 {
                shapes.push(sh);
            }
        }
    }
    Some(ParsedVinylJson {
        width,
        height,
        bg,
        shapes,
    })
}

#[inline]
fn shape_bbox_clamped(
    shape_type: u16,
    cx: f32,
    cy: f32,
    sw: f32,
    sh: f32,
    rot_deg: f32,
    skew: f32,
    pw: usize,
    ph: usize,
) -> Option<(usize, usize, usize, usize)> {
    let pad = 2.0_f32;
    let (hx, hy) = match shape_type {
        1 => (sw.abs() * 0.5, sh.abs() * 0.5),
        16 => {
            let theta = (-90.0_f32 + rot_deg).to_radians();
            let (sin_t, cos_t) = theta.sin_cos();
            let rx = sh.abs().max(1e-3);
            let ry = sw.abs().max(1e-3);
            (
                (rx * cos_t).hypot(ry * sin_t),
                (rx * sin_t).hypot(ry * cos_t),
            )
        }
        2 | 4 | 32 | 64 | 65 | 66 | 67 | 68 | 69 => {
            let sk = if shape_type == 68 { 0.0 } else { skew };
            let hw = (sw.abs() * 0.5).max(1.0);
            let hh = (sh.abs() * 0.5).max(1.0);
            let (sin_t, cos_t) = rot_deg.to_radians().sin_cos();
            let mut max_x = 0.0_f32;
            let mut max_y = 0.0_f32;
            for sx in [-1.0_f32, 1.0_f32] {
                for sy in [-1.0_f32, 1.0_f32] {
                    let px = sx * hw + sk * sy * hh;
                    let py = sy * hh;
                    max_x = max_x.max((px * cos_t - py * sin_t).abs());
                    max_y = max_y.max((px * sin_t + py * cos_t).abs());
                }
            }
            (max_x, max_y)
        }
        _ => return None,
    };

    let x0 = (cx - hx - pad).floor().max(0.0) as usize;
    let x1 = (cx + hx + pad).ceil().clamp(0.0, pw as f32) as usize;
    let y0 = (cy - hy - pad).floor().max(0.0) as usize;
    let y1 = (cy + hy + pad).ceil().clamp(0.0, ph as f32) as usize;
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    Some((x0, y0, x1, y1))
}

/// Exact float32 RGBA Porter-Duff SrcOver rasterizer matching `preview_renderer.py`.
/// When `vinyl.bg[3] == 0`, the output preserves full alpha transparency so the caller's
/// chosen background swatch (checkerboard, studio dark, custom car paint, etc.) shows through.
pub fn render_vinyl_to_color_image(
    vinyl: &ParsedVinylJson,
    max_layers: usize,
    max_dim: u32,
) -> ColorImage {
    let w = vinyl.width.max(1) as f32;
    let h = vinyl.height.max(1) as f32;
    let longest = w.max(h);
    let scale = if max_dim > 0 && longest > max_dim as f32 {
        max_dim as f32 / longest
    } else {
        1.0
    };
    let pw = (w * scale).round().clamp(1.0, 8192.0) as usize;
    let ph = (h * scale).round().clamp(1.0, 8192.0) as usize;

    // Premultiplied float32 RGBA canvas for correct Porter-Duff SrcOver with transparent backgrounds
    let mut canvas = vec![0.0_f32; pw * ph * 4];
    if vinyl.bg[3] > 0 {
        let ba = vinyl.bg[3] as f32 / 255.0;
        let br = (vinyl.bg[0] as f32 / 255.0) * ba;
        let bg = (vinyl.bg[1] as f32 / 255.0) * ba;
        let bb = (vinyl.bg[2] as f32 / 255.0) * ba;
        for px in canvas.chunks_exact_mut(4) {
            px[0] = br;
            px[1] = bg;
            px[2] = bb;
            px[3] = ba;
        }
    }

    let limit = max_layers.min(vinyl.shapes.len());
    const EPS: f32 = 1e-4;

    for sh in &vinyl.shapes[..limit] {
        if sh.a == 0 {
            continue;
        }
        let cx = sh.x * scale;
        let cy = sh.y * scale;
        let sw = sh.w * scale;
        let sh_h = sh.h * scale;
        let rot = sh.rot_deg;
        let skew = if sh.shape_type == 68 || sh.shape_type == 16 {
            0.0
        } else {
            sh.skew
        };

        let Some((x0, y0, x1, y1)) =
            shape_bbox_clamped(sh.shape_type, cx, cy, sw, sh_h, rot, skew, pw, ph)
        else {
            continue;
        };

        let sr = sh.r as f32 / 255.0;
        let sg = sh.g as f32 / 255.0;
        let sb = sh.b as f32 / 255.0;
        let sa_base = sh.a as f32 / 255.0;

        match sh.shape_type {
            1 => {
                let hw = sw.abs() * 0.5;
                let hh = sh_h.abs() * 0.5;
                for y in y0..y1 {
                    let fy = y as f32 + 0.5;
                    if (fy - cy).abs() > hh {
                        continue;
                    }
                    let row_off = y * pw * 4;
                    for x in x0..x1 {
                        let fx = x as f32 + 0.5;
                        if (fx - cx).abs() > hw {
                            continue;
                        }
                        let i = row_off + x * 4;
                        let inv = 1.0 - sa_base;
                        canvas[i] = sr * sa_base + canvas[i] * inv;
                        canvas[i + 1] = sg * sa_base + canvas[i + 1] * inv;
                        canvas[i + 2] = sb * sa_base + canvas[i + 2] * inv;
                        canvas[i + 3] = sa_base + canvas[i + 3] * inv;
                    }
                }
            }
            16 => {
                let theta = (-90.0_f32 + rot).to_radians();
                let (sin_t, cos_t) = theta.sin_cos();
                let rx = sh_h.abs().max(1e-3);
                let ry = sw.abs().max(1e-3);
                let inv_rx2 = 1.0 / (rx * rx);
                let inv_ry2 = 1.0 / (ry * ry);
                for y in y0..y1 {
                    let dy = (y as f32 + 0.5) - cy;
                    let row_off = y * pw * 4;
                    let dy_sin = dy * sin_t;
                    let dy_cos = dy * cos_t;
                    for x in x0..x1 {
                        let dx = (x as f32 + 0.5) - cx;
                        let xr = dx * cos_t + dy_sin;
                        let yr = -dx * sin_t + dy_cos;
                        if xr * xr * inv_rx2 + yr * yr * inv_ry2 <= 1.0 {
                            let i = row_off + x * 4;
                            let inv = 1.0 - sa_base;
                            canvas[i] = sr * sa_base + canvas[i] * inv;
                            canvas[i + 1] = sg * sa_base + canvas[i + 1] * inv;
                            canvas[i + 2] = sb * sa_base + canvas[i + 2] * inv;
                            canvas[i + 3] = sa_base + canvas[i + 3] * inv;
                        }
                    }
                }
            }
            2 | 4 | 32 | 64 | 65 | 66 | 67 | 68 | 69 => {
                let (sin_t, cos_t) = rot.to_radians().sin_cos();
                let inv_hw = 1.0 / sw.abs().mul_add(0.5, 0.0).max(1.0);
                let inv_hh = 1.0 / sh_h.abs().mul_add(0.5, 0.0).max(1.0);
                let st = sh.shape_type;
                for y in y0..y1 {
                    let dy = (y as f32 + 0.5) - cy;
                    let row_off = y * pw * 4;
                    let dy_sin = dy * sin_t;
                    let dy_cos = dy * cos_t;
                    for x in x0..x1 {
                        let dx = (x as f32 + 0.5) - cx;
                        let lx = dx * cos_t + dy_sin;
                        let ly = -dx * sin_t + dy_cos;
                        let u = (lx - skew * ly) * inv_hw;
                        let v = ly * inv_hh;
                        let in_box = u >= -1.0 - EPS
                            && u <= 1.0 + EPS
                            && v >= -1.0 - EPS
                            && v <= 1.0 + EPS;

                        let alpha_mult = if st == 68 {
                            let r = (u * u + v * v).sqrt();
                            (1.0 - r).clamp(0.0, 1.0)
                        } else if !in_box {
                            0.0
                        } else {
                            match st {
                                2 => 1.0,
                                4 => {
                                    if u.abs() <= 0.5 * (v + 1.0) + EPS {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }
                                32 => {
                                    let t = 0.5 * (v + 1.0);
                                    if u * u + t * t <= 1.0 + EPS {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }
                                64 => {
                                    if v >= u - EPS {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }
                                65 => {
                                    let du = u + 1.0;
                                    let dv = v + 1.0;
                                    if du * du + dv * dv <= 4.0 + EPS {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }
                                66 => {
                                    let du = u - 1.0;
                                    let dv = v + 1.0;
                                    if du * du + dv * dv >= 4.0 - EPS {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }
                                67 => {
                                    let du = u + 1.0;
                                    let dv = v + 1.0;
                                    let r2 = du * du + dv * dv;
                                    if r2 <= 4.0 + EPS && r2 >= 1.6889 - EPS {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }
                                69 => (0.5 * (1.0 - v)).clamp(0.0, 1.0),
                                _ => 0.0,
                            }
                        };

                        if alpha_mult <= 0.0 {
                            continue;
                        }
                        let eff_a = sa_base * alpha_mult;
                        let inv = 1.0 - eff_a;
                        let i = row_off + x * 4;
                        canvas[i] = sr * eff_a + canvas[i] * inv;
                        canvas[i + 1] = sg * eff_a + canvas[i + 1] * inv;
                        canvas[i + 2] = sb * eff_a + canvas[i + 2] * inv;
                        canvas[i + 3] = eff_a + canvas[i + 3] * inv;
                    }
                }
            }
            _ => {}
        }
    }

    // Unpremultiply back to straight RGBA u8 for egui::ColorImage::from_rgba_unmultiplied
    let mut out = vec![0u8; pw * ph * 4];
    for (src, dst) in canvas.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let a = src[3].clamp(0.0, 1.0);
        if a > 1e-6 {
            let inv_a = 1.0 / a;
            dst[0] = (src[0] * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[1] = (src[1] * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[2] = (src[2] * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    ColorImage::from_rgba_unmultiplied([pw, ph], &out)
}

#[inline]
fn srgb_premul(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    match a {
        0 => Color32::TRANSPARENT,
        255 => Color32::from_rgba_premultiplied(r, g, b, 255),
        _ => {
            let af = a as f32 / 255.0;
            Color32::from_rgba_premultiplied(
                (r as f32 * af).round() as u8,
                (g as f32 * af).round() as u8,
                (b as f32 * af).round() as u8,
                a,
            )
        }
    }
}

#[inline]
fn push_mesh_vertex(mesh: &mut Mesh, pos: Pos2, color: Color32) -> u32 {
    let idx = mesh.vertices.len() as u32;
    mesh.vertices.push(Vertex {
        pos,
        uv: WHITE_UV,
        color,
    });
    idx
}

#[inline]
fn push_convex_poly(mesh: &mut Mesh, pts: &[Pos2], color: Color32) {
    if pts.len() < 3 {
        return;
    }
    let base = push_mesh_vertex(mesh, pts[0], color);
    let mut prev = push_mesh_vertex(mesh, pts[1], color);
    for &p in &pts[2..] {
        let cur = push_mesh_vertex(mesh, p, color);
        mesh.indices.extend_from_slice(&[base, prev, cur]);
        prev = cur;
    }
}

#[inline]
fn push_solid_rect(mesh: &mut Mesh, rect: Rect, color: Color32) {
    let tl = push_mesh_vertex(mesh, rect.left_top(), color);
    let tr = push_mesh_vertex(mesh, rect.right_top(), color);
    let br = push_mesh_vertex(mesh, rect.right_bottom(), color);
    let bl = push_mesh_vertex(mesh, rect.left_bottom(), color);
    mesh.indices.extend_from_slice(&[tl, tr, br, tl, br, bl]);
}

#[inline]
fn map_uv_to_screen(
    u: f32,
    v: f32,
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    skew: f32,
    sin_t: f32,
    cos_t: f32,
    origin: Pos2,
    scale: f32,
) -> Pos2 {
    let ly = v * hh;
    let lx = u * hw + skew * ly;
    let dx = lx * cos_t - ly * sin_t;
    let dy = lx * sin_t + ly * cos_t;
    Pos2::new(origin.x + (cx + dx) * scale, origin.y + (cy + dy) * scale)
}

#[inline]
fn arc_segments(radius_px: f32, quarter: bool) -> usize {
    let target = if quarter {
        (radius_px * 0.35).clamp(8.0, 32.0)
    } else {
        (radius_px * 0.65).clamp(16.0, 96.0)
    };
    target.round() as usize
}

/// Builds a single GPU-tessellated `egui::Mesh` for the given FH6 vinyl shapes in screen space.
/// All curves adaptively tessellate against `scale` so edges remain razor-sharp at any zoom.
pub fn build_vinyl_vector_mesh(
    vinyl: &ParsedVinylJson,
    max_layers: usize,
    origin: Pos2,
    scale: f32,
) -> Mesh {
    let mut mesh = Mesh::default();
    let limit = max_layers.min(vinyl.shapes.len());
    mesh.vertices.reserve(limit.saturating_mul(6).min(120_000));
    mesh.indices.reserve(limit.saturating_mul(12).min(240_000));

    let bg_rect = Rect::from_min_size(
        origin,
        egui::vec2(vinyl.width.max(1) as f32 * scale, vinyl.height.max(1) as f32 * scale),
    );
    if vinyl.bg[3] > 0 {
        let bg_col = srgb_premul(vinyl.bg[0], vinyl.bg[1], vinyl.bg[2], vinyl.bg[3]);
        push_solid_rect(&mut mesh, bg_rect, bg_col);
    }

    let mut poly: Vec<Pos2> = Vec::with_capacity(96);
    for sh in &vinyl.shapes[..limit] {
        if sh.a == 0 {
            continue;
        }
        let col = srgb_premul(sh.r, sh.g, sh.b, sh.a);
        let cx = sh.x;
        let cy = sh.y;
        let hw = sh.w.abs() * 0.5;
        let hh = sh.h.abs() * 0.5;
        let skew = if sh.shape_type == 68 || sh.shape_type == 16 {
            0.0
        } else {
            sh.skew
        };

        match sh.shape_type {
            // Axis-aligned rectangle
            1 => {
                let rect = Rect::from_center_size(
                    Pos2::new(origin.x + cx * scale, origin.y + cy * scale),
                    egui::vec2(sh.w.abs() * scale, sh.h.abs() * scale),
                );
                push_solid_rect(&mut mesh, rect, col);
            }
            // FH6 rotated ellipse (angle = -90 + rot_deg, rx = h, ry = w)
            16 => {
                let rx = sh.h.abs().max(1e-3);
                let ry = sh.w.abs().max(1e-3);
                let segs = arc_segments(rx.max(ry) * scale, false);
                let (sin_t, cos_t) = (-90.0_f32 + sh.rot_deg).to_radians().sin_cos();
                let center_idx = push_mesh_vertex(
                    &mut mesh,
                    Pos2::new(origin.x + cx * scale, origin.y + cy * scale),
                    col,
                );
                let first_ring = mesh.vertices.len() as u32;
                let step = std::f32::consts::TAU / segs as f32;
                for i in 0..segs {
                    let (sa, ca) = (i as f32 * step).sin_cos();
                    let xr = rx * ca;
                    let yr = ry * sa;
                    let dx = xr * cos_t - yr * sin_t;
                    let dy = xr * sin_t + yr * cos_t;
                    push_mesh_vertex(
                        &mut mesh,
                        Pos2::new(origin.x + (cx + dx) * scale, origin.y + (cy + dy) * scale),
                        col,
                    );
                }
                for i in 0..segs as u32 {
                    let next = (i + 1) % segs as u32;
                    mesh.indices.extend_from_slice(&[
                        center_idx,
                        first_ring + i,
                        first_ring + next,
                    ]);
                }
            }
            // Rotated / skewed rectangle
            2 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let pts = [
                    map_uv_to_screen(-1.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(1.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(-1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                ];
                push_convex_poly(&mut mesh, &pts, col);
            }
            // Isosceles triangle: |u| <= 0.5 * (v + 1)
            4 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let pts = [
                    map_uv_to_screen(0.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(-1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                ];
                push_convex_poly(&mut mesh, &pts, col);
            }
            // Semicircle: t = 0.5*(v+1) >= 0, u^2 + t^2 <= 1
            32 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let segs = arc_segments(hw.max(hh) * scale, false) / 2;
                let segs = segs.max(8);
                poly.clear();
                poly.push(map_uv_to_screen(0.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale));
                for i in 0..=segs {
                    let a = std::f32::consts::PI * (i as f32 / segs as f32);
                    let u = a.cos();
                    let v = 2.0 * a.sin() - 1.0;
                    poly.push(map_uv_to_screen(u, v, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale));
                }
                push_convex_poly(&mut mesh, &poly, col);
            }
            // Right triangle: v >= u
            64 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let pts = [
                    map_uv_to_screen(-1.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    map_uv_to_screen(-1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                ];
                push_convex_poly(&mut mesh, &pts, col);
            }
            // Quarter circle: (u+1)^2 + (v+1)^2 <= 4
            65 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let segs = arc_segments(hw.max(hh) * scale, true);
                poly.clear();
                poly.push(map_uv_to_screen(-1.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale));
                for i in 0..=segs {
                    let a = std::f32::consts::FRAC_PI_2 * (i as f32 / segs as f32);
                    let u = -1.0 + 2.0 * a.cos();
                    let v = -1.0 + 2.0 * a.sin();
                    poly.push(map_uv_to_screen(u, v, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale));
                }
                push_convex_poly(&mut mesh, &poly, col);
            }
            // Concave corner: (u-1)^2 + (v+1)^2 >= 4 inside [-1, 1]^2
            // Triangulated as a clean fan from the solid opposite corner (-1, 1).
            66 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let segs = arc_segments(hw.max(hh) * scale, true);
                let anchor_idx = push_mesh_vertex(
                    &mut mesh,
                    map_uv_to_screen(-1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    col,
                );
                let mut prev_idx = None;
                for i in 0..=segs {
                    let a = std::f32::consts::FRAC_PI_2
                        + std::f32::consts::FRAC_PI_2 * (i as f32 / segs as f32);
                    let u = 1.0 + 2.0 * a.cos();
                    let v = -1.0 + 2.0 * a.sin();
                    let idx = push_mesh_vertex(
                        &mut mesh,
                        map_uv_to_screen(u, v, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                        col,
                    );
                    if let Some(p) = prev_idx {
                        mesh.indices.extend_from_slice(&[anchor_idx, p, idx]);
                    }
                    prev_idx = Some(idx);
                }
            }
            // Quarter arc: 1.6889 <= (u+1)^2 + (v+1)^2 <= 4
            67 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let segs = arc_segments(hw.max(hh) * scale, true);
                let r_in = 1.6889_f32.sqrt();
                let r_out = 2.0_f32;
                let mut prev_pair: Option<(u32, u32)> = None;
                for i in 0..=segs {
                    let a = std::f32::consts::FRAC_PI_2 * (i as f32 / segs as f32);
                    let (sa, ca) = a.sin_cos();
                    let pi = push_mesh_vertex(
                        &mut mesh,
                        map_uv_to_screen(-1.0 + r_in * ca, -1.0 + r_in * sa, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                        col,
                    );
                    let po = push_mesh_vertex(
                        &mut mesh,
                        map_uv_to_screen(-1.0 + r_out * ca, -1.0 + r_out * sa, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                        col,
                    );
                    if let Some((prev_i, prev_o)) = prev_pair {
                        mesh.indices.extend_from_slice(&[prev_i, prev_o, po, prev_i, po, pi]);
                    }
                    prev_pair = Some((pi, po));
                }
            }
            // Radial soft gradient: alpha_mult = (1 - sqrt(u^2 + v^2)).clamp(0, 1)
            68 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let segs = arc_segments(hw.max(hh) * scale, false);
                let transparent = Color32::TRANSPARENT;
                let center_idx = push_mesh_vertex(
                    &mut mesh,
                    map_uv_to_screen(0.0, 0.0, cx, cy, hw, hh, 0.0, sin_t, cos_t, origin, scale),
                    col,
                );
                let first_ring = mesh.vertices.len() as u32;
                let step = std::f32::consts::TAU / segs as f32;
                for i in 0..segs {
                    let (sa, ca) = (i as f32 * step).sin_cos();
                    push_mesh_vertex(
                        &mut mesh,
                        map_uv_to_screen(ca, sa, cx, cy, hw, hh, 0.0, sin_t, cos_t, origin, scale),
                        transparent,
                    );
                }
                for i in 0..segs as u32 {
                    let next = (i + 1) % segs as u32;
                    mesh.indices.extend_from_slice(&[
                        center_idx,
                        first_ring + i,
                        first_ring + next,
                    ]);
                }
            }
            // Linear soft gradient: alpha_mult = (0.5 * (1 - v)).clamp(0, 1)
            69 => {
                let (sin_t, cos_t) = sh.rot_deg.to_radians().sin_cos();
                let transparent = Color32::TRANSPARENT;
                let tl = push_mesh_vertex(
                    &mut mesh,
                    map_uv_to_screen(-1.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    col,
                );
                let tr = push_mesh_vertex(
                    &mut mesh,
                    map_uv_to_screen(1.0, -1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    col,
                );
                let br = push_mesh_vertex(
                    &mut mesh,
                    map_uv_to_screen(1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    transparent,
                );
                let bl = push_mesh_vertex(
                    &mut mesh,
                    map_uv_to_screen(-1.0, 1.0, cx, cy, hw, hh, skew, sin_t, cos_t, origin, scale),
                    transparent,
                );
                mesh.indices.extend_from_slice(&[tl, tr, br, tl, br, bl]);
            }
            _ => {}
        }
    }

    mesh
}

/// Paints `vinyl` directly as crisp, zoom-independent GPU-tessellated vector geometry
/// clipped strictly to the vinyl canvas rectangle.
pub fn paint_vinyl_vector(
    painter: &Painter,
    vinyl: &ParsedVinylJson,
    max_layers: usize,
    origin: Pos2,
    scale: f32,
) {
    let bounds = Rect::from_min_size(
        origin,
        egui::vec2(
            vinyl.width.max(1) as f32 * scale,
            vinyl.height.max(1) as f32 * scale,
        ),
    );
    let clipped = painter.with_clip_rect(painter.clip_rect().intersect(bounds));
    let mesh = build_vinyl_vector_mesh(vinyl, max_layers, origin, scale);
    if !mesh.indices.is_empty() {
        clipped.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_standard_and_compact_payloads_match() {
        let std_val = json!({
            "shapes": [
                {"type": 1, "color": [10, 20, 30, 255], "data": [50, 50, 100, 100]},
                {"type": 16, "color": [255, 0, 0, 200], "data": [50, 50, 10, 30, 0]}
            ]
        });
        let compact_val = json!({
            "width": 100,
            "height": 100,
            "background": [10, 20, 30, 255],
            "shapes": [
                [16, 255, 0, 0, 200, 50, 50, 10, 30, 0]
            ]
        });
        let a = parse_vinyl_json_value(&std_val).unwrap();
        let b = parse_vinyl_from_compact_payload(&compact_val).unwrap();
        assert_eq!(a.width, b.width);
        assert_eq!(a.height, b.height);
        assert_eq!(a.bg, b.bg);
        assert_eq!(a.shapes.len(), b.shapes.len());
        assert_eq!(a.shapes[0].shape_type, b.shapes[0].shape_type);
        assert_eq!(a.shapes[0].w, b.shapes[0].w);
        assert_eq!(a.shapes[0].h, b.shapes[0].h);
    }

    #[test]
    fn ellipse_uses_fh6_minus_90_angle_and_swapped_axes() {
        // With rot_deg = 0: theta = -90°, rx = h = 30, ry = w = 10.
        // In rotated frame (theta = -90°), xr = -dy, yr = dx => vertical semi-axis is rx = 30,
        // horizontal semi-axis is ry = 10.
        let vinyl = ParsedVinylJson {
            width: 100,
            height: 100,
            bg: [0, 0, 0, 0],
            shapes: vec![VinylShape {
                shape_type: 16,
                r: 255,
                g: 0,
                b: 0,
                a: 255,
                x: 50.0,
                y: 50.0,
                w: 10.0,
                h: 30.0,
                rot_deg: 0.0,
                skew: 0.0,
            }],
        };
        let img = render_vinyl_to_color_image(&vinyl, 10, 100);
        // Transparent background outside shape
        assert_eq!(img[(0, 0)].a(), 0);
        // Center is red
        assert_eq!(img[(50, 50)].r(), 255);
        assert_eq!(img[(50, 50)].a(), 255);
        // (50, 75) is 25px below center -> inside vertical semi-axis 30
        assert_eq!(img[(50, 75)].a(), 255);
        // (75, 50) is 25px right of center -> outside horizontal semi-axis 10
        assert_eq!(img[(75, 50)].a(), 0);
    }

    #[test]
    fn rectangle_and_gradients_render_correctly() {
        let vinyl = ParsedVinylJson {
            width: 100,
            height: 100,
            bg: [0, 0, 0, 0],
            shapes: vec![
                // Type 1 rect centered at (20, 20), size 20x20
                VinylShape {
                    shape_type: 1,
                    r: 0,
                    g: 255,
                    b: 0,
                    a: 255,
                    x: 20.0,
                    y: 20.0,
                    w: 20.0,
                    h: 20.0,
                    rot_deg: 0.0,
                    skew: 0.0,
                },
                // Type 68 radial gradient centered at (75, 25), size 40x40
                VinylShape {
                    shape_type: 68,
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                    x: 75.0,
                    y: 25.0,
                    w: 40.0,
                    h: 40.0,
                    rot_deg: 0.0,
                    skew: 0.0,
                },
                // Type 69 linear gradient centered at (50, 75), size 60x40
                VinylShape {
                    shape_type: 69,
                    r: 0,
                    g: 0,
                    b: 255,
                    a: 255,
                    x: 50.0,
                    y: 75.0,
                    w: 60.0,
                    h: 40.0,
                    rot_deg: 0.0,
                    skew: 0.0,
                },
            ],
        };
        let img = render_vinyl_to_color_image(&vinyl, 10, 100);
        // Rect pixel inside vs outside
        assert_eq!(img[(20, 20)].g(), 255);
        assert_eq!(img[(5, 5)].a(), 0);
        // Radial gradient: center more opaque than outer rim
        assert!(img[(75, 25)].a() > img[(90, 25)].a());
        // Linear gradient: top more opaque than bottom
        assert!(img[(50, 58)].a() > img[(50, 92)].a());
    }

    #[test]
    fn rotated_rect_with_skew_and_primitives_render_without_panic() {
        let types = [2u16, 4, 32, 64, 65, 66, 67];
        for st in types {
            let vinyl = ParsedVinylJson {
                width: 80,
                height: 80,
                bg: [20, 20, 20, 255],
                shapes: vec![VinylShape {
                    shape_type: st,
                    r: 200,
                    g: 100,
                    b: 50,
                    a: 200,
                    x: 40.0,
                    y: 40.0,
                    w: 40.0,
                    h: 30.0,
                    rot_deg: 25.0,
                    skew: 0.3,
                }],
            };
            let img = render_vinyl_to_color_image(&vinyl, 1, 80);
            assert_eq!(img.size, [80, 80]);
            // Ensure at least one pixel changed from background [20, 20, 20]
            let changed = img.pixels.iter().any(|p| p.r() > 25);
            assert!(changed, "primitive type {st} produced no visible pixels");
        }
    }

    #[test]
    fn vector_mesh_tessellates_every_fh6_shape_with_valid_indices() {
        let all_types = [1u16, 2, 4, 16, 32, 64, 65, 66, 67, 68, 69];
        let shapes: Vec<VinylShape> = all_types
            .iter()
            .map(|&st| VinylShape {
                shape_type: st,
                r: 220,
                g: 120,
                b: 60,
                a: 200,
                x: 50.0,
                y: 50.0,
                w: 40.0,
                h: 30.0,
                rot_deg: 20.0,
                skew: 0.25,
            })
            .collect();
        let vinyl = ParsedVinylJson {
            width: 100,
            height: 100,
            bg: [10, 10, 10, 255],
            shapes,
        };
        let mesh = build_vinyl_vector_mesh(&vinyl, vinyl.shapes.len(), Pos2::ZERO, 4.0);
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        let max_idx = mesh.vertices.len() as u32;
        assert!(mesh.indices.iter().all(|&i| i < max_idx));
    }

    #[test]
    fn srgb_premul_avoids_gamma_overbrightening() {
        let c = srgb_premul(253, 255, 114, 53);
        assert_eq!(c, Color32::from_rgba_premultiplied(53, 53, 24, 53));
        assert_eq!(srgb_premul(10, 20, 30, 0), Color32::TRANSPARENT);
        assert_eq!(srgb_premul(10, 20, 30, 255), Color32::from_rgba_premultiplied(10, 20, 30, 255));
    }
}
