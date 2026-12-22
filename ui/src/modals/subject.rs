use crate::image_util;
use crate::theme::Theme;
use crate::widgets;
use egui::{
    Align2, Color32, ColorImage, Event, Key, PointerButton, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SubjectTool {
    SamAdd,
    SamSub,
    SamBox,
    SmartBrushAdd,
    SmartBrushSub,
    BrushAdd,
    BrushSub,
    MagicAdd,
    MagicSub,
    RectAdd,
    RectSub,
    EllipseAdd,
    EllipseSub,
}

#[derive(Clone, Copy, Debug)]
pub struct SamPromptPt {
    pub x: f32, // normalized 0..=1
    pub y: f32, // normalized 0..=1
    pub label: f32, // 1.0 = +, 0.0 = -, 2.0 = box top-left, 3.0 = box bottom-right
}

impl SubjectTool {
    fn is_sam_click(self) -> bool {
        matches!(self, Self::SamAdd | Self::SamSub)
    }

    fn is_add(self) -> bool {
        matches!(
            self,
            Self::SamAdd
                | Self::BrushAdd
                | Self::SmartBrushAdd
                | Self::MagicAdd
                | Self::RectAdd
                | Self::EllipseAdd
        )
    }

    fn is_brush_like(self) -> bool {
        matches!(
            self,
            Self::BrushAdd | Self::BrushSub | Self::SmartBrushAdd | Self::SmartBrushSub
        )
    }

    fn is_smart_brush(self) -> bool {
        matches!(self, Self::SmartBrushAdd | Self::SmartBrushSub)
    }

    fn is_magic(self) -> bool {
        matches!(self, Self::MagicAdd | Self::MagicSub)
    }

    fn is_shape(self) -> bool {
        matches!(
            self,
            Self::SamBox
                | Self::RectAdd
                | Self::RectSub
                | Self::EllipseAdd
                | Self::EllipseSub
        )
    }

    fn is_ellipse(self) -> bool {
        matches!(self, Self::EllipseAdd | Self::EllipseSub)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MaskViewMode {
    Tint,
    Contour,
    MaskBW,
    Cutout,
}

pub struct SubjectModal {
    pub open: bool,
    pub image_path: String,
    pub image_texture: Option<TextureHandle>,
    pub mask_w: u32,
    pub mask_h: u32,
    pub mask: Vec<u8>, // 0..=255 grayscale
    source_rgb: Vec<[u8; 3]>,
    source_rgb_key: String,
    source_oklab: Vec<[f32; 3]>,
    edge_map: Vec<f32>,
    overlay_rgba: Vec<Color32>,
    full_dirty: bool,
    dirty_rect: Option<[usize; 4]>, // [min_x, min_y, max_x, max_y] inclusive
    pub overlay_tex: Option<TextureHandle>,
    pub loading: bool,
    pub error: Option<String>,
    pub tool: SubjectTool,
    pub view_mode: MaskViewMode,
    pub brush_size: f32,
    pub feather_px: u32,
    pub smart_tolerance: f32, // 5.0..=100.0
    pub overlay_opacity: f32, // 0.2..=0.9
    pub show_original: bool,
    pub zoom: f32,
    pub pan: Vec2,
    pub sam_ready: bool,
    pub sam_loading: bool,
    pub sam_error: Option<String>,
    pub sam_points: Vec<SamPromptPt>,
    pub undo_stack: Vec<Vec<u8>>,
    pub redo_stack: Vec<Vec<u8>>,
    drag_start: Option<[i32; 2]>,
    drag_curr: Option<[i32; 2]>,
    last_pt: Option<[i32; 2]>,
    smart_seed_rgb: Option<[f32; 3]>,
    smart_fg_samples: Vec<[f32; 3]>,
    smart_stroke_bbox: Option<[usize; 4]>,
    smart_stroke_mask: Vec<u8>,
    smart_stroke_backup: Vec<u8>,
    smart_stroke_val: u8,
    smart_sam_merge_mode: Option<u8>,
    smart_sam_merge_backup: Vec<u8>,
}

#[derive(Clone, Copy)]
struct HeapNode {
    cost: f32,
    x: i32,
    y: i32,
}

impl PartialEq for HeapNode {
    fn eq(&self, other: &Self) -> bool {
        self.cost == other.cost && self.x == other.x && self.y == other.y
    }
}

impl Eq for HeapNode {}

impl Ord for HeapNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .partial_cmp(&self.cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| self.y.cmp(&other.y))
            .then_with(|| self.x.cmp(&other.x))
    }
}

impl PartialOrd for HeapNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn rgb_to_oklab(rgb: [u8; 3]) -> [f32; 3] {
    let r = srgb_to_linear(rgb[0] as f32 / 255.0);
    let g = srgb_to_linear(rgb[1] as f32 / 255.0);
    let b = srgb_to_linear(rgb[2] as f32 / 255.0);

    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    [
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    ]
}

#[inline]
fn oklab_dist(a: [f32; 3], b: [f32; 3], l_weight: f32) -> f32 {
    let dl = (a[0] - b[0]) * l_weight;
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    (dl * dl + da * da + db * db).sqrt()
}

fn compute_edge_map(oklab: &[[f32; 3]], w: usize, h: usize) -> Vec<f32> {
    let mut edges = vec![0.0f32; w * h];
    if w < 3 || h < 3 || oklab.len() != w * h {
        return edges;
    }
    let l_w = 0.55f32;
    for y in 1..h - 1 {
        let rm = (y - 1) * w;
        let r0 = y * w;
        let rp = (y + 1) * w;
        for x in 1..w - 1 {
            // Scharr-weighted gradient across Oklab channels (luminance attenuated).
            let mut gx = [0.0f32; 3];
            let mut gy = [0.0f32; 3];
            let tl = oklab[rm + x - 1];
            let tc = oklab[rm + x];
            let tr = oklab[rm + x + 1];
            let ml = oklab[r0 + x - 1];
            let mr = oklab[r0 + x + 1];
            let bl = oklab[rp + x - 1];
            let bc = oklab[rp + x];
            let br = oklab[rp + x + 1];
            for c in 0..3 {
                gx[c] = (3.0 * tr[c] + 10.0 * mr[c] + 3.0 * br[c])
                    - (3.0 * tl[c] + 10.0 * ml[c] + 3.0 * bl[c]);
                gy[c] = (3.0 * bl[c] + 10.0 * bc[c] + 3.0 * br[c])
                    - (3.0 * tl[c] + 10.0 * tc[c] + 3.0 * tr[c]);
            }
            let mag = (l_w * l_w * (gx[0] * gx[0] + gy[0] * gy[0])
                + gx[1] * gx[1]
                + gy[1] * gy[1]
                + gx[2] * gx[2]
                + gy[2] * gy[2])
                .sqrt()
                / 32.0;
            edges[r0 + x] = mag;
        }
    }
    edges
}

#[inline]
fn color_dist_redmean(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    let r_mean = (a[0] + b[0]) * 0.5;
    let d2 = (2.0 + r_mean / 256.0) * dr * dr
        + 4.0 * dg * dg
        + (2.0 + (255.0 - r_mean) / 256.0) * db * db;
    // Normalize roughly into 0..=255 scale (max sqrt(9 * 255^2) = 765)
    d2.sqrt() / 3.0
}

fn mask_to_overlay_color(m: u8, opacity: f32, mode: MaskViewMode) -> Color32 {
    let op = opacity.clamp(0.2, 0.9);
    match mode {
        MaskViewMode::Tint => {
            if m > 127 {
                Color32::from_rgba_unmultiplied(10, 132, 255, (op * 120.0).round() as u8)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, (op * 225.0).round() as u8)
            }
        }
        MaskViewMode::MaskBW => Color32::from_rgba_unmultiplied(m, m, m, 255),
        MaskViewMode::Cutout => {
            if m >= 245 {
                Color32::TRANSPARENT
            } else {
                let bg_alpha = ((255 - m) as f32 * (0.65 + op * 0.35)).round().clamp(0.0, 255.0) as u8;
                Color32::from_rgba_unmultiplied(18, 18, 22, bg_alpha)
            }
        }
        MaskViewMode::Contour => Color32::TRANSPARENT,
    }
}

impl Default for SubjectModal {
    fn default() -> Self {
        let mask = vec![255u8; 256 * 256];
        let opacity = 0.55_f32;
        let view_mode = MaskViewMode::Tint;
        let overlay_rgba = mask
            .iter()
            .map(|&m| mask_to_overlay_color(m, opacity, view_mode))
            .collect();
        Self {
            open: false,
            image_path: String::new(),
            image_texture: None,
            mask_w: 256,
            mask_h: 256,
            mask,
            source_rgb: Vec::new(),
            source_rgb_key: String::new(),
            source_oklab: Vec::new(),
            edge_map: Vec::new(),
            overlay_rgba,
            full_dirty: true,
            dirty_rect: None,
            overlay_tex: None,
            loading: false,
            error: None,
            tool: SubjectTool::SamAdd,
            view_mode,
            brush_size: 32.0,
            feather_px: 4,
            smart_tolerance: 22.0,
            overlay_opacity: opacity,
            show_original: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            sam_ready: false,
            sam_loading: false,
            sam_error: None,
            sam_points: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            drag_start: None,
            drag_curr: None,
            last_pt: None,
            smart_seed_rgb: None,
            smart_fg_samples: Vec::new(),
            smart_stroke_bbox: None,
            smart_stroke_mask: Vec::new(),
            smart_stroke_backup: Vec::new(),
            smart_stroke_val: 255,
            smart_sam_merge_mode: None,
            smart_sam_merge_backup: Vec::new(),
        }
    }
}

impl SubjectModal {
    pub fn open_for_image(&mut self, path: String, img_tex: Option<TextureHandle>) {
        self.open = true;
        self.image_path = path;
        self.image_texture = img_tex;
        self.mask_w = 0;
        self.mask_h = 0;
        self.mask.clear();
        self.source_rgb.clear();
        self.source_rgb_key.clear();
        self.source_oklab.clear();
        self.edge_map.clear();
        self.overlay_rgba.clear();
        self.overlay_tex = None;
        self.loading = true;
        self.error = None;
        self.full_dirty = false;
        self.dirty_rect = None;
        self.drag_start = None;
        self.drag_curr = None;
        self.last_pt = None;
        self.smart_seed_rgb = None;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.show_original = false;
        self.sam_ready = false;
        self.sam_loading = true;
        self.sam_error = None;
        self.sam_points.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.smart_sam_merge_mode = None;
        self.smart_sam_merge_backup.clear();
    }

    pub fn set_sam_ready(&mut self, ready: bool, err: Option<String>) {
        self.sam_loading = false;
        self.sam_ready = ready;
        self.sam_error = err;
    }

    /// Apply an EdgeSAM predicted mask while preserving undo history.
    pub fn apply_sam_mask_data_url(&mut self, data_url: &str) -> bool {
        let Some(bytes) = image_util::decode_data_url(data_url) else {
            return false;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            return false;
        };
        let gray = img.to_luma8();
        if gray.width() == 0 || gray.height() == 0 {
            return false;
        }
        let target_w = if self.mask_w == 0 { gray.width() } else { self.mask_w };
        let target_h = if self.mask_h == 0 { gray.height() } else { self.mask_h };
        let pred_raw: Vec<u8> = if gray.width() == target_w && gray.height() == target_h {
            gray.into_raw()
        } else {
            image::imageops::resize(
                &gray,
                target_w,
                target_h,
                image::imageops::FilterType::Triangle,
            )
            .into_raw()
        };

        if let Some(merge_val) = self.smart_sam_merge_mode.take() {
            let backup = std::mem::take(&mut self.smart_sam_merge_backup);
            if backup.len() == pred_raw.len() {
                self.mask_w = target_w;
                self.mask_h = target_h;
                self.mask = if merge_val >= 128 {
                    backup
                        .into_iter()
                        .zip(pred_raw)
                        .map(|(b, p)| b.max(p))
                        .collect()
                } else {
                    backup
                        .into_iter()
                        .zip(pred_raw)
                        .map(|(b, p)| b.min(255u8.saturating_sub(p)))
                        .collect()
                };
                self.sam_loading = false;
                self.rebuild_overlay_full();
                return true;
            }
        }
        self.smart_sam_merge_backup.clear();

        if self.has_valid_mask() {
            self.push_undo();
        }
        self.mask_w = target_w;
        self.mask_h = target_h;
        self.mask = pred_raw;
        self.sam_loading = false;
        self.rebuild_overlay_full();
        true
    }

    pub fn has_valid_mask(&self) -> bool {
        if self.mask_w == 0 || self.mask_h == 0 {
            return false;
        }
        let expected = (self.mask_w as usize).saturating_mul(self.mask_h as usize);
        expected > 0 && self.mask.len() == expected && self.overlay_rgba.len() == expected
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
        if loading {
            self.error = None;
            self.drag_start = None;
            self.drag_curr = None;
            self.last_pt = None;
            self.smart_seed_rgb = None;
        }
    }

    pub fn set_error(&mut self, msg: String) {
        self.loading = false;
        self.error = Some(msg);
        self.drag_start = None;
        self.drag_curr = None;
        self.last_pt = None;
        self.smart_seed_rgb = None;
        self.smart_fg_samples.clear();
        self.smart_stroke_bbox = None;
        self.smart_stroke_mask.clear();
        self.smart_stroke_backup.clear();
        self.smart_sam_merge_mode = None;
        self.smart_sam_merge_backup.clear();
    }

    pub fn load_mask_from_data_url(&mut self, data_url: &str) -> bool {
        let Some(bytes) = image_util::decode_data_url(data_url) else {
            return false;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            return false;
        };
        let gray = img.to_luma8();
        if gray.width() == 0 || gray.height() == 0 {
            return false;
        }
        self.mask_w = gray.width();
        self.mask_h = gray.height();
        self.mask = gray.into_raw();
        self.source_rgb.clear();
        self.source_rgb_key.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.drag_start = None;
        self.drag_curr = None;
        self.last_pt = None;
        self.smart_seed_rgb = None;
        self.loading = false;
        self.error = None;
        self.rebuild_overlay_full();
        true
    }

    fn ensure_source_rgb(&mut self) -> bool {
        if !self.has_valid_mask() || self.image_path.is_empty() {
            return false;
        }
        let key = format!("{}|{}x{}", self.image_path, self.mask_w, self.mask_h);
        if self.source_rgb_key == key && self.source_rgb.len() == self.mask.len() {
            return true;
        }
        let Ok(img) = image::open(&self.image_path) else {
            return false;
        };
        let rgb = if img.width() == self.mask_w && img.height() == self.mask_h {
            img.to_rgb8()
        } else {
            image::imageops::resize(
                &img.to_rgb8(),
                self.mask_w,
                self.mask_h,
                image::imageops::FilterType::Triangle,
            )
        };
        self.source_rgb = rgb
            .pixels()
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        self.source_oklab = self.source_rgb.iter().copied().map(rgb_to_oklab).collect();
        self.edge_map = compute_edge_map(&self.source_oklab, self.mask_w as usize, self.mask_h as usize);
        self.source_rgb_key = key;
        true
    }

    fn sample_seed_rgb(&self, cx: i32, cy: i32, radius: i32) -> Option<[f32; 3]> {
        if self.source_rgb.len() != self.mask.len() || self.mask_w == 0 || self.mask_h == 0 {
            return None;
        }
        let mw = self.mask_w as i32;
        let mh = self.mask_h as i32;
        let r = radius.clamp(0, 4);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(mw - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(mh - 1);
        if x0 > x1 || y0 > y1 {
            return None;
        }
        let mut sr = 0.0f32;
        let mut sg = 0.0f32;
        let mut sb = 0.0f32;
        let mut cnt = 0.0f32;
        let w = self.mask_w as usize;
        for y in y0..=y1 {
            let row = y as usize * w;
            for x in x0..=x1 {
                let p = self.source_rgb[row + x as usize];
                sr += p[0] as f32;
                sg += p[1] as f32;
                sb += p[2] as f32;
                cnt += 1.0;
            }
        }
        if cnt > 0.0 {
            Some([sr / cnt, sg / cnt, sb / cnt])
        } else {
            None
        }
    }

    fn rebuild_overlay_full(&mut self) {
        if self.mask.is_empty() || self.mask_w == 0 || self.mask_h == 0 {
            self.overlay_rgba.clear();
            self.full_dirty = false;
            self.dirty_rect = None;
            return;
        }
        let len = self.mask.len();
        if self.overlay_rgba.len() != len {
            self.overlay_rgba.resize(len, Color32::TRANSPARENT);
        }
        let op = self.overlay_opacity;
        let mode = self.view_mode;
        if mode == MaskViewMode::Contour {
            let w = self.mask_w as usize;
            let h = self.mask_h as usize;
            let edge_col = Color32::from_rgba_unmultiplied(70, 200, 255, (op * 255.0).round().clamp(90.0, 255.0) as u8);
            for y in 0..h {
                let row = y * w;
                let ym = y.saturating_sub(1);
                let yp = (y + 1).min(h - 1);
                for x in 0..w {
                    let v = self.mask[row + x] > 127;
                    let xm = x.saturating_sub(1);
                    let xp = (x + 1).min(w - 1);
                    let is_edge = (self.mask[ym * w + x] > 127) != v
                        || (self.mask[yp * w + x] > 127) != v
                        || (self.mask[row + xm] > 127) != v
                        || (self.mask[row + xp] > 127) != v;
                    self.overlay_rgba[row + x] = if is_edge { edge_col } else { Color32::TRANSPARENT };
                }
            }
        } else {
            for (dst, &m) in self.overlay_rgba.iter_mut().zip(self.mask.iter()) {
                *dst = mask_to_overlay_color(m, op, mode);
            }
        }
        self.full_dirty = true;
        self.dirty_rect = None;
    }

    fn update_overlay_rect(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        if !self.has_valid_mask() {
            return;
        }
        let w = self.mask_w as usize;
        let h = self.mask_h as usize;
        let op = self.overlay_opacity;
        let mode = self.view_mode;
        if mode == MaskViewMode::Contour {
            let ex0 = x0.saturating_sub(1);
            let ey0 = y0.saturating_sub(1);
            let ex1 = (x1 + 1).min(w - 1);
            let ey1 = (y1 + 1).min(h - 1);
            let edge_col = Color32::from_rgba_unmultiplied(70, 200, 255, (op * 255.0).round().clamp(90.0, 255.0) as u8);
            for y in ey0..=ey1 {
                let row = y * w;
                let ym = y.saturating_sub(1);
                let yp = (y + 1).min(h - 1);
                for x in ex0..=ex1 {
                    let v = self.mask[row + x] > 127;
                    let xm = x.saturating_sub(1);
                    let xp = (x + 1).min(w - 1);
                    let is_edge = (self.mask[ym * w + x] > 127) != v
                        || (self.mask[yp * w + x] > 127) != v
                        || (self.mask[row + xm] > 127) != v
                        || (self.mask[row + xp] > 127) != v;
                    self.overlay_rgba[row + x] = if is_edge { edge_col } else { Color32::TRANSPARENT };
                }
            }
            self.mark_dirty(ex0, ey0, ex1, ey1);
        } else {
            for y in y0..=y1 {
                let row = y * w;
                for x in x0..=x1 {
                    self.overlay_rgba[row + x] = mask_to_overlay_color(self.mask[row + x], op, mode);
                }
            }
            self.mark_dirty(x0, y0, x1, y1);
        }
    }

    fn mark_dirty(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        self.dirty_rect = Some(match self.dirty_rect {
            Some([ax0, ay0, ax1, ay1]) => [ax0.min(x0), ay0.min(y0), ax1.max(x1), ay1.max(y1)],
            None => [x0, y0, x1, y1],
        });
    }

    fn push_undo(&mut self) {
        if !self.has_valid_mask() {
            return;
        }
        if self.undo_stack.len() >= 30 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.mask.clone());
        self.redo_stack.clear();
    }

    fn paint_circle(&mut self, cx: i32, cy: i32, r: f32, val: u8) {
        if !self.has_valid_mask() {
            return;
        }
        let ri = r.ceil() as i32;
        let r2 = r * r;
        let mw = self.mask_w as i32;
        let mh = self.mask_h as i32;
        let x0 = (cx - ri).max(0);
        let x1 = (cx + ri).min(mw - 1);
        let y0 = (cy - ri).max(0);
        let y1 = (cy + ri).min(mh - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let w = self.mask_w as usize;
        for y in y0..=y1 {
            let dy = y - cy;
            let row = y as usize * w;
            for x in x0..=x1 {
                let dx = x - cx;
                if (dx * dx + dy * dy) as f32 <= r2 {
                    self.mask[row + x as usize] = val;
                }
            }
        }
        self.update_overlay_rect(x0 as usize, y0 as usize, x1 as usize, y1 as usize);
    }

    /// Adaptive geodesic smart brush:
    /// 1) Works in Oklab space (luminance attenuated) with a precomputed Scharr edge map so
    ///    shadows/highlights on the same material fill smoothly without breaking on noise.
    /// 2) Uses local 8-connected Dijkstra (geodesic cost) inside the brush circle, guided by
    ///    both the adaptive foreground samples (`smart_fg_samples`) and local background ring.
    /// 3) Seals tiny enclosed holes inside each dab (2 passes) and records the stroke bbox for
    ///    a fast local Guided Filter refinement at the end of the stroke.
    fn paint_smart_circle(&mut self, cx: i32, cy: i32, r: f32, val: u8, seed_rgb: [f32; 3]) {
        if !self.has_valid_mask() || self.source_rgb.len() != self.mask.len() {
            self.paint_circle(cx, cy, r, val);
            return;
        }
        if self.source_oklab.len() != self.mask.len() || self.edge_map.len() != self.mask.len() {
            self.source_oklab = self.source_rgb.iter().copied().map(rgb_to_oklab).collect();
            self.edge_map =
                compute_edge_map(&self.source_oklab, self.mask_w as usize, self.mask_h as usize);
        }
        let mw = self.mask_w as i32;
        let mh = self.mask_h as i32;
        if cx < 0 || cy < 0 || cx >= mw || cy >= mh {
            return;
        }
        let ri = r.ceil() as i32;
        let r2 = (r * r).max(1.0);
        let x0 = (cx - ri).max(0);
        let x1 = (cx + ri).min(mw - 1);
        let y0 = (cy - ri).max(0);
        let y1 = (cy + ri).min(mh - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let bw = (x1 - x0 + 1) as usize;
        let bh = (y1 - y0 + 1) as usize;
        let w = self.mask_w as usize;

        let seed_lab = rgb_to_oklab([
            seed_rgb[0].round().clamp(0.0, 255.0) as u8,
            seed_rgb[1].round().clamp(0.0, 255.0) as u8,
            seed_rgb[2].round().clamp(0.0, 255.0) as u8,
        ]);
        if self.smart_fg_samples.is_empty() {
            self.smart_fg_samples.push(seed_lab);
        }

        // Convert UI tolerance (4..=80) into Oklab thresholds.
        let tol_norm = (self.smart_tolerance.clamp(4.0, 80.0) / 80.0).clamp(0.05, 1.0);
        // Keep enough luminance weight so dark objects (helmet, tires, leather) stay distinct
        // from neutral mid-gray asphalt/background.
        let l_weight = 0.78f32;
        let seed_tol = 0.045 + tol_norm * 0.22;
        // Generous radius-scaled budget so interior pixels reach the full brush circle,
        // while strong structural edges stop the fill crisply before the background.
        let radius_scale = (r / 12.0).max(1.0);
        let max_geo_cost = (0.22 + tol_norm * 0.70) * radius_scale;
        let edge_barrier = 0.045 + tol_norm * 0.11;

        let min_fg_dist = |lab: [f32; 3], samples: &[[f32; 3]]| -> f32 {
            let mut best = f32::INFINITY;
            for &s in samples {
                let d = oklab_dist(lab, s, l_weight);
                if d < best {
                    best = d;
                }
            }
            best
        };

        // Pick the seed pixel inside the brush that matches the foreground model.
        let center_lab = self.source_oklab[cy as usize * w + cx as usize];
        let seed_pt = if min_fg_dist(center_lab, &self.smart_fg_samples) <= seed_tol {
            Some((cx, cy))
        } else {
            let sr = (r * 0.35).ceil().clamp(1.0, 12.0) as i32;
            let sx0 = (cx - sr).max(x0);
            let sx1 = (cx + sr).min(x1);
            let sy0 = (cy - sr).max(y0);
            let sy1 = (cy + sr).min(y1);
            let mut best: Option<(i32, i32, f32)> = None;
            for py in sy0..=sy1 {
                let row = py as usize * w;
                for px in sx0..=sx1 {
                    let lab = self.source_oklab[row + px as usize];
                    let d = min_fg_dist(lab, &self.smart_fg_samples);
                    if d <= seed_tol && best.map(|b| d < b.2).unwrap_or(true) {
                        best = Some((px, py, d));
                    }
                }
            }
            best.map(|(bx, by, _)| (bx, by))
        };
        let Some((sx, sy)) = seed_pt else {
            return;
        };

        // Gently adapt the FG model only if the new center is STILL close to the original stroke seed,
        // preventing gradual drift from a dark object (helmet/jacket) onto gray asphalt/background.
        let sx_lab = self.source_oklab[sy as usize * w + sx as usize];
        if self.smart_fg_samples.len() < 4 {
            let d_existing = min_fg_dist(sx_lab, &self.smart_fg_samples);
            let d_orig = oklab_dist(sx_lab, seed_lab, l_weight);
            if d_existing > 0.03 && d_orig <= seed_tol * 0.65 {
                self.smart_fg_samples.push(sx_lab);
            }
        }

        // Collect a few local BG reference colors from the outer ring (pixels clearly not matching FG).
        let mut bg_samples: Vec<[f32; 3]> = Vec::with_capacity(8);
        let ring_r2_min = (r * 0.78) * (r * 0.78);
        let step_ring = ((r * 0.35).round() as i32).max(1);
        for py in (y0..=y1).step_by(step_ring as usize) {
            let dy = (py - cy) as f32;
            let row = py as usize * w;
            for px in (x0..=x1).step_by(step_ring as usize) {
                let dx = (px - cx) as f32;
                let d2 = dx * dx + dy * dy;
                if d2 < ring_r2_min || d2 > r2 {
                    continue;
                }
                let lab = self.source_oklab[row + px as usize];
                if min_fg_dist(lab, &self.smart_fg_samples) > seed_tol * 1.15 {
                    if bg_samples.len() < 8 {
                        bg_samples.push(lab);
                    }
                }
            }
        }

        // Local 8-connected Dijkstra geodesic expansion inside the brush circle.
        let mut dist = vec![f32::INFINITY; bw * bh];
        let mut hit = vec![false; bw * bh];
        let mut heap = BinaryHeap::new();
        let slidx = (sy - y0) as usize * bw + (sx - x0) as usize;
        dist[slidx] = 0.0;
        heap.push(HeapNode {
            cost: 0.0,
            x: sx,
            y: sy,
        });

        const NEIGHBORS: [(i32, i32, f32); 8] = [
            (-1, 0, 1.0),
            (1, 0, 1.0),
            (0, -1, 1.0),
            (0, 1, 1.0),
            (-1, -1, std::f32::consts::SQRT_2),
            (1, -1, std::f32::consts::SQRT_2),
            (-1, 1, std::f32::consts::SQRT_2),
            (1, 1, std::f32::consts::SQRT_2),
        ];

        while let Some(node) = heap.pop() {
            let lidx = (node.y - y0) as usize * bw + (node.x - x0) as usize;
            if node.cost > dist[lidx] {
                continue;
            }
            hit[lidx] = true;
            let pidx = node.y as usize * w + node.x as usize;
            let plab = self.source_oklab[pidx];

            for (ox, oy, geom) in NEIGHBORS {
                let nx = node.x + ox;
                let ny = node.y + oy;
                if nx < x0 || nx > x1 || ny < y0 || ny > y1 {
                    continue;
                }
                let dx = (nx - cx) as f32;
                let dy = (ny - cy) as f32;
                if dx * dx + dy * dy > r2 {
                    continue;
                }
                let nlidx = (ny - y0) as usize * bw + (nx - x0) as usize;
                let nidx = ny as usize * w + nx as usize;
                let nlab = self.source_oklab[nidx];
                let d_fg = min_fg_dist(nlab, &self.smart_fg_samples);
                if d_fg > seed_tol * 1.15 {
                    continue;
                }
                let edge_n = self.edge_map[nidx];
                if edge_n > edge_barrier && d_fg > seed_tol * 0.30 {
                    continue;
                }
                if !bg_samples.is_empty() {
                    let mut d_bg = f32::INFINITY;
                    for &b in &bg_samples {
                        let d = oklab_dist(nlab, b, l_weight);
                        if d < d_bg {
                            d_bg = d;
                        }
                    }
                    if d_bg < d_fg * 0.90 {
                        continue;
                    }
                }
                let d_step = oklab_dist(nlab, plab, l_weight);
                // Very low interior traversal cost lets the selection reach the full brush radius,
                // while real object edges act as a hard magnetic stop.
                let step_cost = geom * (0.0002 + d_step * 0.75 + edge_n * 5.0 + d_fg * 0.12);
                let new_cost = node.cost + step_cost;
                if new_cost <= max_geo_cost && new_cost < dist[nlidx] {
                    dist[nlidx] = new_cost;
                    heap.push(HeapNode {
                        cost: new_cost,
                        x: nx,
                        y: ny,
                    });
                }
            }
        }

        // Fill tiny enclosed holes inside this dab (2 fast passes of 4-neighbor hole sealing).
        let mut closed = hit;
        for _ in 0..2 {
            let prev = closed.clone();
            for ly in 1..bh.saturating_sub(1) {
                let row = ly * bw;
                for lx in 1..bw.saturating_sub(1) {
                    let i = row + lx;
                    if !prev[i] {
                        let n = usize::from(prev[i - 1])
                            + usize::from(prev[i + 1])
                            + usize::from(prev[i - bw])
                            + usize::from(prev[i + bw]);
                        if n >= 3 {
                            closed[i] = true;
                        }
                    }
                }
            }
        }

        for ly in 0..bh {
            let y = y0 as usize + ly;
            let row_m = y * w;
            let row_l = ly * bw;
            for lx in 0..bw {
                if closed[row_l + lx] {
                    self.mask[row_m + x0 as usize + lx] = val;
                }
            }
        }
        let ux0 = x0 as usize;
        let uy0 = y0 as usize;
        let ux1 = x1 as usize;
        let uy1 = y1 as usize;
        self.smart_stroke_bbox = Some(match self.smart_stroke_bbox {
            Some([ax0, ay0, ax1, ay1]) => [ax0.min(ux0), ay0.min(uy0), ax1.max(ux1), ay1.max(uy1)],
            None => [ux0, uy0, ux1, uy1],
        });
        self.update_overlay_rect(ux0, uy0, ux1, uy1);
    }

    /// Fast local Guided Filter on a ROI using grayscale guidance from `source_rgb`.
    /// Snaps smart-brush mask boundaries to sub-pixel image contours and removes stair-stepping.
    fn guided_filter_mask_roi(&mut self, bbox: [usize; 4], radius: usize, eps: f32) {
        if !self.has_valid_mask() || self.source_rgb.len() != self.mask.len() || radius == 0 {
            return;
        }
        let mw = self.mask_w as usize;
        let mh = self.mask_h as usize;
        let pad = radius + 2;
        let x0 = bbox[0].saturating_sub(pad);
        let y0 = bbox[1].saturating_sub(pad);
        let x1 = (bbox[2] + pad).min(mw - 1);
        let y1 = (bbox[3] + pad).min(mh - 1);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let rw = x1 - x0 + 1;
        let rh = y1 - y0 + 1;
        let n = rw * rh;

        let mut g = vec![0.0f32; n];
        let mut p = vec![0.0f32; n];
        for ly in 0..rh {
            let sy = y0 + ly;
            let srow = sy * mw;
            let lrow = ly * rw;
            for lx in 0..rw {
                let idx = srow + x0 + lx;
                let rgb = self.source_rgb[idx];
                g[lrow + lx] = (0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32)
                    / 255.0;
                p[lrow + lx] = self.mask[idx] as f32 / 255.0;
            }
        }

        let box_mean = |src: &[f32]| -> Vec<f32> {
            let mut tmp = vec![0.0f32; n];
            let mut dst = vec![0.0f32; n];
            // Horizontal pass
            for y in 0..rh {
                let row = y * rw;
                let mut sum = 0.0f32;
                let mut cnt = 0usize;
                for x in 0..=radius.min(rw - 1) {
                    sum += src[row + x];
                    cnt += 1;
                }
                for x in 0..rw {
                    tmp[row + x] = sum / cnt as f32;
                    let add_x = x + radius + 1;
                    if add_x < rw {
                        sum += src[row + add_x];
                        cnt += 1;
                    }
                    if x >= radius {
                        sum -= src[row + x - radius];
                        cnt -= 1;
                    }
                }
            }
            // Vertical pass
            for x in 0..rw {
                let mut sum = 0.0f32;
                let mut cnt = 0usize;
                for y in 0..=radius.min(rh - 1) {
                    sum += tmp[y * rw + x];
                    cnt += 1;
                }
                for y in 0..rh {
                    dst[y * rw + x] = sum / cnt as f32;
                    let add_y = y + radius + 1;
                    if add_y < rh {
                        sum += tmp[add_y * rw + x];
                        cnt += 1;
                    }
                    if y >= radius {
                        sum -= tmp[(y - radius) * rw + x];
                        cnt -= 1;
                    }
                }
            }
            dst
        };

        let mean_g = box_mean(&g);
        let mean_p = box_mean(&p);
        let gg: Vec<f32> = g.iter().map(|&v| v * v).collect();
        let gp: Vec<f32> = g.iter().zip(p.iter()).map(|(&a, &b)| a * b).collect();
        let mean_gg = box_mean(&gg);
        let mean_gp = box_mean(&gp);

        let mut a = vec![0.0f32; n];
        let mut b = vec![0.0f32; n];
        for i in 0..n {
            let var_g = (mean_gg[i] - mean_g[i] * mean_g[i]).max(0.0);
            let cov_gp = mean_gp[i] - mean_g[i] * mean_p[i];
            let ai = cov_gp / (var_g + eps);
            a[i] = ai;
            b[i] = mean_p[i] - ai * mean_g[i];
        }

        let mean_a = box_mean(&a);
        let mean_b = box_mean(&b);

        for ly in 0..rh {
            let sy = y0 + ly;
            let srow = sy * mw;
            let lrow = ly * rw;
            for lx in 0..rw {
                let i = lrow + lx;
                let q = (mean_a[i] * g[i] + mean_b[i]).clamp(0.0, 1.0);
                self.mask[srow + x0 + lx] = (q * 255.0).round() as u8;
            }
        }
        self.update_overlay_rect(x0, y0, x1, y1);
    }

    /// Morphological Close (dilate then erode): seals holes & thin cracks without growing outer silhouette.
    fn morph_close(&mut self, radius: usize) {
        if !self.has_valid_mask() || radius == 0 {
            return;
        }
        self.morph_dilate(radius);
        self.morph_erode(radius);
    }

    /// Deferred Smart Brush preview: paints the EXACT full brush circle live with zero lag.
    /// Actual object-vs-background refinement runs once when the mouse is released (`finalize_smart_stroke`).
    fn paint_smart_stroke_circle(&mut self, cx: i32, cy: i32, r: f32, val: u8) {
        if !self.has_valid_mask() {
            return;
        }
        if self.smart_stroke_mask.len() != self.mask.len() {
            self.smart_stroke_mask = vec![0u8; self.mask.len()];
            self.smart_stroke_backup = self.mask.clone();
            self.smart_stroke_val = val;
        }
        let mw = self.mask_w as i32;
        let mh = self.mask_h as i32;
        let ri = r.ceil() as i32;
        let r2 = (r * r).max(1.0);
        let x0 = (cx - ri).max(0);
        let x1 = (cx + ri).min(mw - 1);
        let y0 = (cy - ri).max(0);
        let y1 = (cy + ri).min(mh - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let w = self.mask_w as usize;
        for y in y0..=y1 {
            let dy = y - cy;
            let row = y as usize * w;
            for x in x0..=x1 {
                let dx = x - cx;
                if (dx * dx + dy * dy) as f32 <= r2 {
                    let idx = row + x as usize;
                    self.smart_stroke_mask[idx] = 255;
                    self.mask[idx] = val;
                }
            }
        }
        let ux0 = x0 as usize;
        let uy0 = y0 as usize;
        let ux1 = x1 as usize;
        let uy1 = y1 as usize;
        self.smart_stroke_bbox = Some(match self.smart_stroke_bbox {
            Some([ax0, ay0, ax1, ay1]) => [ax0.min(ux0), ay0.min(uy0), ax1.max(ux1), ay1.max(uy1)],
            None => [ux0, uy0, ux1, uy1],
        });
        self.update_overlay_rect(ux0, uy0, ux1, uy1);
    }

    fn paint_smart_stroke_line(&mut self, a: [i32; 2], b: [i32; 2], r: f32, val: u8) {
        let dx = (b[0] - a[0]) as f32;
        let dy = (b[1] - a[1]) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (r * 0.25).max(1.0);
        let steps = (dist / step).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = (a[0] as f32 + dx * t).round() as i32;
            let y = (a[1] as f32 + dy * t).round() as i32;
            self.paint_smart_stroke_circle(x, y, r, val);
        }
    }

    /// Build EdgeSAM prompts (bounding box + interior positive + exterior negative points)
    /// from the painted Smart Brush stroke so AI cleanly extracts the exact object.
    fn build_smart_stroke_sam_prompts(&mut self) -> Option<Vec<SamPromptPt>> {
        let bbox = self.smart_stroke_bbox.take()?;
        if !self.has_valid_mask() || self.smart_stroke_mask.len() != self.mask.len() {
            return None;
        }
        let mw = self.mask_w as usize;
        let mh = self.mask_h as usize;
        let mw_f = mw.max(1) as f32;
        let mh_f = mh.max(1) as f32;
        let pad = 6usize;
        let x0 = bbox[0].saturating_sub(pad);
        let y0 = bbox[1].saturating_sub(pad);
        let x1 = (bbox[2] + pad).min(mw - 1);
        let y1 = (bbox[3] + pad).min(mh - 1);
        if x1 <= x0 + 2 || y1 <= y0 + 2 {
            return None;
        }

        let mut pts = Vec::with_capacity(14);
        pts.push(SamPromptPt {
            x: (x0 as f32 / mw_f).clamp(0.0, 1.0),
            y: (y0 as f32 / mh_f).clamp(0.0, 1.0),
            label: 2.0,
        });
        pts.push(SamPromptPt {
            x: (x1 as f32 / mw_f).clamp(0.0, 1.0),
            y: (y1 as f32 / mh_f).clamp(0.0, 1.0),
            label: 3.0,
        });

        let rw = x1 - x0 + 1;
        let rh = y1 - y0 + 1;
        // Sample up to 6 positive points well inside the stroke mask.
        let mut pos_count = 0usize;
        let mut neg_count = 0usize;
        let step_x = (rw / 5).max(3);
        let step_y = (rh / 5).max(3);
        for ly in (step_y / 2..rh).step_by(step_y) {
            let y = y0 + ly;
            for lx in (step_x / 2..rw).step_by(step_x) {
                let x = x0 + lx;
                let idx = y * mw + x;
                if self.smart_stroke_mask[idx] > 0 {
                    // Prefer points surrounded by stroke pixels (avoid edges right on background).
                    let margin = 4usize;
                    let deep = x >= margin
                        && x + margin < mw
                        && y >= margin
                        && y + margin < mh
                        && self.smart_stroke_mask[idx - margin] > 0
                        && self.smart_stroke_mask[idx + margin] > 0
                        && self.smart_stroke_mask[(y - margin) * mw + x] > 0
                        && self.smart_stroke_mask[(y + margin) * mw + x] > 0;
                    if deep && pos_count < 6 {
                        pts.push(SamPromptPt {
                            x: (x as f32 / mw_f).clamp(0.0, 1.0),
                            y: (y as f32 / mh_f).clamp(0.0, 1.0),
                            label: 1.0,
                        });
                        pos_count += 1;
                    }
                } else if neg_count < 6 {
                    pts.push(SamPromptPt {
                        x: (x as f32 / mw_f).clamp(0.0, 1.0),
                        y: (y as f32 / mh_f).clamp(0.0, 1.0),
                        label: 0.0,
                    });
                    neg_count += 1;
                }
            }
        }
        // Fallback center positive point if stroke was very thin.
        if pos_count == 0 {
            let cx = ((bbox[0] + bbox[2]) / 2) as f32 / mw_f;
            let cy = ((bbox[1] + bbox[3]) / 2) as f32 / mh_f;
            pts.push(SamPromptPt {
                x: cx.clamp(0.0, 1.0),
                y: cy.clamp(0.0, 1.0),
                label: 1.0,
            });
        }

        // Keep backup to merge the EdgeSAM result cleanly (without overwriting prior mask edits).
        self.smart_sam_merge_mode = Some(self.smart_stroke_val);
        self.smart_sam_merge_backup = std::mem::take(&mut self.smart_stroke_backup);
        self.smart_stroke_mask.clear();
        Some(pts)
    }

    /// Finalizes a deferred Smart Brush stroke on mouse release (offline fallback):
    /// uses spatially-smoothed Oklab FG/BG probability (zero confetti!) + hole sealing + Guided Filter.
    fn finalize_smart_stroke(&mut self) {
        let Some(bbox) = self.smart_stroke_bbox.take() else {
            self.smart_stroke_mask.clear();
            self.smart_stroke_backup.clear();
            return;
        };
        if !self.has_valid_mask()
            || self.smart_stroke_mask.len() != self.mask.len()
            || self.smart_stroke_backup.len() != self.mask.len()
        {
            self.smart_stroke_mask.clear();
            self.smart_stroke_backup.clear();
            return;
        }
        if self.source_rgb.len() != self.mask.len() {
            self.smart_stroke_mask.clear();
            self.smart_stroke_backup.clear();
            return;
        }
        if self.source_oklab.len() != self.mask.len() || self.edge_map.len() != self.mask.len() {
            self.source_oklab = self.source_rgb.iter().copied().map(rgb_to_oklab).collect();
            self.edge_map =
                compute_edge_map(&self.source_oklab, self.mask_w as usize, self.mask_h as usize);
        }

        let mw = self.mask_w as usize;
        let mh = self.mask_h as usize;
        let val = self.smart_stroke_val;

        // Restore original mask before applying the refined object selection.
        self.mask.copy_from_slice(&self.smart_stroke_backup);

        // Expand bbox to sample background colors around the stroke.
        let pad = 20usize;
        let x0 = bbox[0].saturating_sub(pad);
        let y0 = bbox[1].saturating_sub(pad);
        let x1 = (bbox[2] + pad).min(mw - 1);
        let y1 = (bbox[3] + pad).min(mh - 1);
        let rw = x1 - x0 + 1;
        let rh = y1 - y0 + 1;
        let n = rw * rh;

        let mut fg_samples: Vec<[f32; 3]> = Vec::new();
        let mut bg_samples: Vec<[f32; 3]> = Vec::new();
        let step = (rw.max(rh) / 16).max(2);
        // Sample FG only from the deeper interior of the stroke, BG from strictly outside.
        for ly in (0..rh).step_by(step) {
            let y = y0 + ly;
            let row = y * mw;
            for lx in (0..rw).step_by(step) {
                let x = x0 + lx;
                let idx = row + x;
                let lab = self.source_oklab[idx];
                if self.smart_stroke_mask[idx] > 0 {
                    let deep = x >= 6
                        && x + 6 < mw
                        && y >= 6
                        && y + 6 < mh
                        && self.smart_stroke_mask[idx - 6] > 0
                        && self.smart_stroke_mask[idx + 6] > 0
                        && self.smart_stroke_mask[(y - 6) * mw + x] > 0
                        && self.smart_stroke_mask[(y + 6) * mw + x] > 0;
                    if deep && fg_samples.len() < 20 {
                        fg_samples.push(lab);
                    }
                } else if bg_samples.len() < 24 {
                    bg_samples.push(lab);
                }
            }
        }
        if fg_samples.is_empty() {
            for ly in (0..rh).step_by(step) {
                let y = y0 + ly;
                for lx in (0..rw).step_by(step) {
                    let idx = y * mw + x0 + lx;
                    if self.smart_stroke_mask[idx] > 0 && fg_samples.len() < 16 {
                        fg_samples.push(self.source_oklab[idx]);
                    }
                }
            }
        }
        if fg_samples.is_empty() {
            self.smart_stroke_mask.clear();
            self.smart_stroke_backup.clear();
            self.update_overlay_rect(bbox[0], bbox[1], bbox[2], bbox[3]);
            return;
        }

        let l_weight = 0.72f32;
        let tol_norm = (self.smart_tolerance.clamp(4.0, 80.0) / 80.0).clamp(0.05, 1.0);
        // Compute a continuous FG probability [0..1] per pixel.
        let mut prob = vec![0.0f32; n];
        for ly in 0..rh {
            let y = y0 + ly;
            let srow = y * mw;
            let lrow = ly * rw;
            for lx in 0..rw {
                let idx = srow + x0 + lx;
                if self.smart_stroke_mask[idx] == 0 {
                    continue;
                }
                let lab = self.source_oklab[idx];
                let mut d_fg = f32::INFINITY;
                for &f in &fg_samples {
                    let d = oklab_dist(lab, f, l_weight);
                    if d < d_fg {
                        d_fg = d;
                    }
                }
                let mut d_bg = f32::INFINITY;
                for &b in &bg_samples {
                    let d = oklab_dist(lab, b, l_weight);
                    if d < d_bg {
                        d_bg = d;
                    }
                }
                let prob_val = if bg_samples.is_empty() || d_bg.is_infinite() {
                    1.0
                } else {
                    let denom = (d_fg + d_bg).max(1e-4);
                    (d_bg / denom).clamp(0.0, 1.0)
                };
                prob[lrow + lx] = prob_val;
            }
        }

        // Spatial smoothness: 2 passes of separable box blur (r=2) eliminate all texture confetti.
        let blur_r = 2usize;
        let mut tmp = vec![0.0f32; n];
        for _ in 0..2 {
            for y in 0..rh {
                let row = y * rw;
                let mut sum = 0.0f32;
                let mut cnt = 0usize;
                for x in 0..=blur_r.min(rw - 1) {
                    sum += prob[row + x];
                    cnt += 1;
                }
                for x in 0..rw {
                    tmp[row + x] = sum / cnt as f32;
                    let ax = x + blur_r + 1;
                    if ax < rw {
                        sum += prob[row + ax];
                        cnt += 1;
                    }
                    if x >= blur_r {
                        sum -= prob[row + x - blur_r];
                        cnt -= 1;
                    }
                }
            }
            for x in 0..rw {
                let mut sum = 0.0f32;
                let mut cnt = 0usize;
                for y in 0..=blur_r.min(rh - 1) {
                    sum += tmp[y * rw + x];
                    cnt += 1;
                }
                for y in 0..rh {
                    prob[y * rw + x] = sum / cnt as f32;
                    let ay = y + blur_r + 1;
                    if ay < rh {
                        sum += tmp[ay * rw + x];
                        cnt += 1;
                    }
                    if y >= blur_r {
                        sum -= tmp[(y - blur_r) * rw + x];
                        cnt -= 1;
                    }
                }
            }
        }

        let thresh = 0.56 - tol_norm * 0.22;
        let mut keep = vec![false; n];
        for ly in 0..rh {
            let srow = (y0 + ly) * mw;
            let lrow = ly * rw;
            for lx in 0..rw {
                let idx = srow + x0 + lx;
                if self.smart_stroke_mask[idx] > 0 && prob[lrow + lx] >= thresh {
                    keep[lrow + lx] = true;
                }
            }
        }

        // Seal tiny enclosed holes (2 passes).
        for _ in 0..2 {
            let prev = keep.clone();
            for ly in 1..rh.saturating_sub(1) {
                let row = ly * rw;
                for lx in 1..rw.saturating_sub(1) {
                    let i = row + lx;
                    if !prev[i] && self.smart_stroke_mask[(y0 + ly) * mw + x0 + lx] > 0 {
                        let c = usize::from(prev[i - 1])
                            + usize::from(prev[i + 1])
                            + usize::from(prev[i - rw])
                            + usize::from(prev[i + rw]);
                        if c >= 3 {
                            keep[i] = true;
                        }
                    }
                }
            }
        }

        for ly in 0..rh {
            let y = y0 + ly;
            let srow = y * mw;
            let lrow = ly * rw;
            for lx in 0..rw {
                if keep[lrow + lx] {
                    self.mask[srow + x0 + lx] = val;
                }
            }
        }

        self.smart_stroke_mask.clear();
        self.smart_stroke_backup.clear();
        self.update_overlay_rect(x0, y0, x1, y1);
        self.guided_filter_mask_roi([x0, y0, x1, y1], 2, 0.002);
    }

    /// Continuous interpolated brush segment — prevents skipping points on fast mouse motion.
    fn paint_line(&mut self, a: [i32; 2], b: [i32; 2], r: f32, val: u8, smart_seed: Option<[f32; 3]>) {
        let dx = (b[0] - a[0]) as f32;
        let dy = (b[1] - a[1]) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = if smart_seed.is_some() {
            (r * 0.45).max(2.0)
        } else {
            (r * 0.25).max(1.0)
        };
        let steps = (dist / step).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = (a[0] as f32 + dx * t).round() as i32;
            let y = (a[1] as f32 + dy * t).round() as i32;
            if let Some(seed) = smart_seed {
                self.paint_smart_circle(x, y, r, val, seed);
            } else {
                self.paint_circle(x, y, r, val);
            }
        }
    }

    /// Flood-fill Magic Wand selection based on perceptual RGB similarity from clicked pixel.
    fn magic_flood_fill(&mut self, sx: i32, sy: i32, val: u8, tolerance: f32) {
        if !self.has_valid_mask() || self.source_rgb.len() != self.mask.len() {
            return;
        }
        let mw = self.mask_w as i32;
        let mh = self.mask_h as i32;
        if sx < 0 || sy < 0 || sx >= mw || sy >= mh {
            return;
        }
        let w = self.mask_w as usize;
        let h = self.mask_h as usize;
        let sidx = sy as usize * w + sx as usize;
        let sp = self.source_rgb[sidx];
        let seed = [sp[0] as f32, sp[1] as f32, sp[2] as f32];
        let tol = tolerance.clamp(2.0, 120.0);

        let mut visited = vec![false; w * h];
        let mut queue = VecDeque::new();
        visited[sidx] = true;
        queue.push_back((sx as usize, sy as usize));
        let mut min_x = sx as usize;
        let mut max_x = sx as usize;
        let mut min_y = sy as usize;
        let mut max_y = sy as usize;

        while let Some((x, y)) = queue.pop_front() {
            let idx = y * w + x;
            self.mask[idx] = val;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);

            let neighbors = [
                (x.wrapping_sub(1), y, x > 0),
                (x + 1, y, x + 1 < w),
                (x, y.wrapping_sub(1), y > 0),
                (x, y + 1, y + 1 < h),
            ];
            for (nx, ny, ok) in neighbors {
                if !ok {
                    continue;
                }
                let nidx = ny * w + nx;
                if visited[nidx] {
                    continue;
                }
                let p = self.source_rgb[nidx];
                if color_dist_redmean([p[0] as f32, p[1] as f32, p[2] as f32], seed) <= tol {
                    visited[nidx] = true;
                    queue.push_back((nx, ny));
                }
            }
        }
        self.update_overlay_rect(min_x, min_y, max_x, max_y);
    }

    fn paint_rect(&mut self, a: [i32; 2], b: [i32; 2], val: u8) {
        if !self.has_valid_mask() {
            return;
        }
        let x0 = a[0].min(b[0]).max(0);
        let x1 = a[0].max(b[0]).min(self.mask_w as i32 - 1);
        let y0 = a[1].min(b[1]).max(0);
        let y1 = a[1].max(b[1]).min(self.mask_h as i32 - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let w = self.mask_w as usize;
        for y in y0..=y1 {
            let row = y as usize * w;
            for x in x0..=x1 {
                self.mask[row + x as usize] = val;
            }
        }
        self.update_overlay_rect(x0 as usize, y0 as usize, x1 as usize, y1 as usize);
    }

    fn paint_ellipse(&mut self, a: [i32; 2], b: [i32; 2], val: u8) {
        if !self.has_valid_mask() {
            return;
        }
        let cx = (a[0] + b[0]) as f32 * 0.5;
        let cy = (a[1] + b[1]) as f32 * 0.5;
        let rx = ((a[0] - b[0]).abs() as f32 * 0.5).max(1.0);
        let ry = ((a[1] - b[1]).abs() as f32 * 0.5).max(1.0);
        let x0 = a[0].min(b[0]).max(0);
        let x1 = a[0].max(b[0]).min(self.mask_w as i32 - 1);
        let y0 = a[1].min(b[1]).max(0);
        let y1 = a[1].max(b[1]).min(self.mask_h as i32 - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let w = self.mask_w as usize;
        let inv_rx2 = 1.0 / (rx * rx);
        let inv_ry2 = 1.0 / (ry * ry);
        for y in y0..=y1 {
            let dy = y as f32 - cy;
            let row = y as usize * w;
            for x in x0..=x1 {
                let dx = x as f32 - cx;
                if dx * dx * inv_rx2 + dy * dy * inv_ry2 <= 1.0 {
                    self.mask[row + x as usize] = val;
                }
            }
        }
        self.update_overlay_rect(x0 as usize, y0 as usize, x1 as usize, y1 as usize);
    }

    fn morph_dilate(&mut self, radius: usize) {
        if !self.has_valid_mask() || radius == 0 {
            return;
        }
        let w = self.mask_w as usize;
        let h = self.mask_h as usize;
        let mut tmp = vec![0u8; w * h];
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let mut m = 0u8;
                let x0 = x.saturating_sub(radius);
                let x1 = (x + radius).min(w - 1);
                for xx in x0..=x1 {
                    m = m.max(self.mask[row + xx]);
                }
                tmp[row + x] = m;
            }
        }
        for y in 0..h {
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius).min(h - 1);
            let row = y * w;
            for x in 0..w {
                let mut m = 0u8;
                for yy in y0..=y1 {
                    m = m.max(tmp[yy * w + x]);
                }
                self.mask[row + x] = m;
            }
        }
        self.rebuild_overlay_full();
    }

    fn morph_erode(&mut self, radius: usize) {
        if !self.has_valid_mask() || radius == 0 {
            return;
        }
        let w = self.mask_w as usize;
        let h = self.mask_h as usize;
        let mut tmp = vec![255u8; w * h];
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let mut m = 255u8;
                let x0 = x.saturating_sub(radius);
                let x1 = (x + radius).min(w - 1);
                for xx in x0..=x1 {
                    m = m.min(self.mask[row + xx]);
                }
                tmp[row + x] = m;
            }
        }
        for y in 0..h {
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius).min(h - 1);
            let row = y * w;
            for x in 0..w {
                let mut m = 255u8;
                for yy in y0..=y1 {
                    m = m.min(tmp[yy * w + x]);
                }
                self.mask[row + x] = m;
            }
        }
        self.rebuild_overlay_full();
    }

    fn smooth_mask(&mut self, radius: usize) {
        if !self.has_valid_mask() || radius == 0 {
            return;
        }
        let gray = image::GrayImage::from_raw(self.mask_w, self.mask_h, self.mask.clone())
            .expect("valid mask");
        let blurred = decal_lab_core::subject::apply_feather(&gray, radius as u32);
        self.mask = blurred
            .into_raw()
            .into_iter()
            .map(|v| {
                // Gently tighten blurred edge around 128 so silhouettes stay crisp
                let s = ((v as f32 - 127.5) * 1.4 + 127.5).round().clamp(0.0, 255.0);
                s as u8
            })
            .collect();
        self.rebuild_overlay_full();
    }

    fn keep_largest_component(&mut self) {
        if !self.has_valid_mask() {
            return;
        }
        let w = self.mask_w as usize;
        let h = self.mask_h as usize;
        let n = w * h;
        let mut labels = vec![0u32; n];
        let mut best_label = 0u32;
        let mut best_size = 0usize;
        let mut cur_label = 0u32;
        let mut queue = VecDeque::new();

        for idx in 0..n {
            if self.mask[idx] <= 127 || labels[idx] != 0 {
                continue;
            }
            cur_label += 1;
            labels[idx] = cur_label;
            queue.push_back(idx);
            let mut size = 0usize;
            while let Some(p) = queue.pop_front() {
                size += 1;
                let x = p % w;
                let y = p / w;
                if x > 0 && self.mask[p - 1] > 127 && labels[p - 1] == 0 {
                    labels[p - 1] = cur_label;
                    queue.push_back(p - 1);
                }
                if x + 1 < w && self.mask[p + 1] > 127 && labels[p + 1] == 0 {
                    labels[p + 1] = cur_label;
                    queue.push_back(p + 1);
                }
                if y > 0 && self.mask[p - w] > 127 && labels[p - w] == 0 {
                    labels[p - w] = cur_label;
                    queue.push_back(p - w);
                }
                if y + 1 < h && self.mask[p + w] > 127 && labels[p + w] == 0 {
                    labels[p + w] = cur_label;
                    queue.push_back(p + w);
                }
            }
            if size > best_size {
                best_size = size;
                best_label = cur_label;
            }
        }
        if best_label > 0 {
            for i in 0..n {
                if labels[i] != best_label {
                    self.mask[i] = 0;
                }
            }
            self.rebuild_overlay_full();
        }
    }

    fn fill_holes(&mut self) {
        if !self.has_valid_mask() {
            return;
        }
        let w = self.mask_w as usize;
        let h = self.mask_h as usize;
        let n = w * h;
        let mut reachable = vec![false; n];
        let mut queue = VecDeque::new();

        for x in 0..w {
            for y in [0, h - 1] {
                let idx = y * w + x;
                if self.mask[idx] <= 127 && !reachable[idx] {
                    reachable[idx] = true;
                    queue.push_back(idx);
                }
            }
        }
        for y in 0..h {
            for x in [0, w - 1] {
                let idx = y * w + x;
                if self.mask[idx] <= 127 && !reachable[idx] {
                    reachable[idx] = true;
                    queue.push_back(idx);
                }
            }
        }
        while let Some(p) = queue.pop_front() {
            let x = p % w;
            let y = p / w;
            if x > 0 && self.mask[p - 1] <= 127 && !reachable[p - 1] {
                reachable[p - 1] = true;
                queue.push_back(p - 1);
            }
            if x + 1 < w && self.mask[p + 1] <= 127 && !reachable[p + 1] {
                reachable[p + 1] = true;
                queue.push_back(p + 1);
            }
            if y > 0 && self.mask[p - w] <= 127 && !reachable[p - w] {
                reachable[p - w] = true;
                queue.push_back(p - w);
            }
            if y + 1 < h && self.mask[p + w] <= 127 && !reachable[p + w] {
                reachable[p + w] = true;
                queue.push_back(p + w);
            }
        }
        let mut changed = false;
        for i in 0..n {
            if self.mask[i] <= 127 && !reachable[i] {
                self.mask[i] = 255;
                changed = true;
            }
        }
        if changed {
            self.rebuild_overlay_full();
        }
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.mask.clone());
            self.mask = prev;
            self.rebuild_overlay_full();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.mask.clone());
            self.mask = next;
            self.rebuild_overlay_full();
        }
    }

    fn coverage_pct(&self) -> u32 {
        if self.mask.is_empty() {
            return 0;
        }
        let fg = self.mask.iter().filter(|&&m| m > 127).count();
        ((fg as f32 / self.mask.len() as f32) * 100.0).round() as u32
    }

    fn ensure_overlay(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if !self.has_valid_mask() {
            return None;
        }
        if self.full_dirty || self.overlay_tex.is_none() {
            let img = ColorImage {
                size: [self.mask_w as usize, self.mask_h as usize],
                pixels: self.overlay_rgba.clone(),
            };
            self.overlay_tex = Some(ctx.load_texture("subj_overlay_tex", img, TextureOptions::LINEAR));
            self.full_dirty = false;
            self.dirty_rect = None;
        } else if let Some([x0, y0, x1, y1]) = self.dirty_rect.take() {
            let w = self.mask_w as usize;
            let h = self.mask_h as usize;
            if x0 <= x1 && y0 <= y1 && x1 < w && y1 < h {
                let pw = x1 - x0 + 1;
                let ph = y1 - y0 + 1;
                let mut sub_pixels = Vec::with_capacity(pw * ph);
                for y in y0..=y1 {
                    let row = y * w;
                    sub_pixels.extend_from_slice(&self.overlay_rgba[row + x0..=row + x1]);
                }
                let sub_img = ColorImage {
                    size: [pw, ph],
                    pixels: sub_pixels,
                };
                if let Some(tex) = self.overlay_tex.as_mut() {
                    tex.set_partial([x0, y0], sub_img, TextureOptions::LINEAR);
                }
            }
        }
        self.overlay_tex.as_ref()
    }
}

pub enum SubjectAction {
    None,
    Redetect(String),
    Reset(String),
    SamPredict {
        path: String,
        points: Vec<SamPromptPt>,
        mask_w: u32,
        mask_h: u32,
    },
    Save {
        path: String,
        mask_data_url: String,
        feather_px: u32,
    },
}

fn icon_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    size: Vec2,
    selected: bool,
    enabled: bool,
    tooltip: &str,
    paint_fn: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = enabled && resp.hovered();
        let bg = if selected {
            theme.btn_bg_active
        } else if hovered {
            theme.btn_bg_hover
        } else {
            theme.btn_bg
        };
        let border = if selected {
            theme.accent
        } else if hovered {
            theme.border_strong
        } else {
            theme.border
        };
        let fg = if !enabled {
            theme.text_muted.linear_multiply(0.45)
        } else if selected {
            theme.accent
        } else {
            theme.text_primary
        };
        let p = ui.painter();
        p.rect_filled(rect, 7.0, bg);
        p.rect_stroke(rect, 7.0, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        paint_fn(p, rect, fg);
    }
    if enabled {
        resp.on_hover_text(tooltip)
    } else {
        resp.on_disabled_hover_text(tooltip)
    }
}

fn draw_undo_redo_icon(p: &egui::Painter, r: Rect, col: Color32, is_redo: bool) {
    let cx = r.center().x;
    let cy = r.center().y;
    let stroke = Stroke::new(2.0_f32, col);
    let sx = if is_redo { -1.0 } else { 1.0 };
    let pt = |ox: f32, oy: f32| Pos2::new(cx + ox * sx, cy + oy);

    // U-turn curved arrow matching the user's reference (left-pointing for Undo, mirrored for Redo)
    let mut pts = Vec::with_capacity(14);
    pts.push(pt(-4.0, 5.0));
    pts.push(pt(2.5, 5.0));
    for i in 0..=8 {
        let a = std::f32::consts::FRAC_PI_2 - (i as f32 / 8.0) * std::f32::consts::PI;
        pts.push(pt(2.5 + 4.0 * a.cos(), 1.0 + 4.0 * a.sin()));
    }
    pts.push(pt(-6.5, -3.0));
    p.add(egui::Shape::line(pts, stroke));
    let tip = pt(-6.5, -3.0);
    p.line_segment([tip, pt(-3.0, -6.5)], stroke);
    p.line_segment([tip, pt(-3.0, 0.5)], stroke);
}

fn draw_sign_badge(p: &egui::Painter, r: Rect, is_add: bool) {
    let c = Pos2::new(r.right() - 5.5, r.top() + 5.5);
    p.circle_filled(c, 5.2, Color32::from_rgba_unmultiplied(16, 18, 24, 240));
    let col = if is_add {
        Color32::from_rgb(56, 220, 130)
    } else {
        Color32::from_rgb(255, 96, 96)
    };
    let s = Stroke::new(1.8_f32, col);
    p.line_segment([Pos2::new(c.x - 2.8, c.y), Pos2::new(c.x + 2.8, c.y)], s);
    if is_add {
        p.line_segment([Pos2::new(c.x, c.y - 2.8), Pos2::new(c.x, c.y + 2.8)], s);
    }
}

fn draw_sparkle(p: &egui::Painter, c: Pos2, radius: f32, col: Color32) {
    let inner = radius * 0.34;
    let pts = vec![
        Pos2::new(c.x, c.y - radius),
        Pos2::new(c.x + inner, c.y - inner),
        Pos2::new(c.x + radius, c.y),
        Pos2::new(c.x + inner, c.y + inner),
        Pos2::new(c.x, c.y + radius),
        Pos2::new(c.x - inner, c.y + inner),
        Pos2::new(c.x - radius, c.y),
        Pos2::new(c.x - inner, c.y - inner),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

fn draw_paintbrush(p: &egui::Painter, c: Pos2, col: Color32, s: Stroke) {
    // Handle (upper-right to middle)
    let p_top = Pos2::new(c.x + 4.8, c.y - 4.8);
    let p_mid = Pos2::new(c.x - 0.8, c.y + 0.8);
    p.line_segment([p_top, p_mid], Stroke::new(2.3_f32, col));
    // Ferrule collar
    p.line_segment(
        [Pos2::new(c.x - 2.2, c.y - 0.6), Pos2::new(c.x + 0.6, c.y + 2.2)],
        s,
    );
    // Bristle tip (lower-left teardrop)
    let tip = vec![
        Pos2::new(c.x - 1.5, c.y + 0.2),
        Pos2::new(c.x + 0.2, c.y + 1.5),
        Pos2::new(c.x - 1.8, c.y + 5.2),
        Pos2::new(c.x - 6.0, c.y + 5.8),
        Pos2::new(c.x - 5.2, c.y + 1.8),
    ];
    p.add(egui::Shape::convex_polygon(tip, col, Stroke::NONE));
}

fn draw_eraser(p: &egui::Painter, c: Pos2, col: Color32, s: Stroke) {
    let body = vec![
        Pos2::new(c.x - 5.8, c.y + 2.2),
        Pos2::new(c.x + 0.8, c.y - 4.4),
        Pos2::new(c.x + 5.2, c.y),
        Pos2::new(c.x - 1.4, c.y + 6.6),
    ];
    p.add(egui::Shape::convex_polygon(body.clone(), Color32::TRANSPARENT, s));
    let band = vec![
        Pos2::new(c.x - 5.8, c.y + 2.2),
        Pos2::new(c.x - 2.8, c.y - 0.8),
        Pos2::new(c.x + 1.6, c.y + 3.6),
        Pos2::new(c.x - 1.4, c.y + 6.6),
    ];
    p.add(egui::Shape::convex_polygon(band, col, Stroke::NONE));
    // Baseline
    p.line_segment(
        [Pos2::new(c.x - 1.4, c.y + 6.6), Pos2::new(c.x + 5.6, c.y + 6.6)],
        Stroke::new(1.4_f32, col),
    );
}

fn draw_tool_icon(p: &egui::Painter, r: Rect, col: Color32, tool: SubjectTool) {
    let c = r.center();
    let s = Stroke::new(1.6_f32, col);
    match tool {
        SubjectTool::SamAdd | SubjectTool::SamSub => {
            // AI sparkle star clearly represents EdgeSAM object segmentation
            draw_sparkle(p, Pos2::new(c.x - 1.8, c.y + 1.0), 6.2, col);
            p.circle_filled(Pos2::new(c.x - 6.8, c.y - 4.2), 1.3, col);
            draw_sign_badge(p, r, tool == SubjectTool::SamAdd);
        }
        SubjectTool::SamBox => {
            // Corner brackets + centered AI sparkle star
            let b = Rect::from_center_size(c, Vec2::splat(14.0));
            let k = 4.2;
            for (x, dx) in [(b.left(), k), (b.right(), -k)] {
                for (y, dy) in [(b.top(), k), (b.bottom(), -k)] {
                    p.line_segment([Pos2::new(x, y), Pos2::new(x + dx, y)], s);
                    p.line_segment([Pos2::new(x, y), Pos2::new(x, y + dy)], s);
                }
            }
            draw_sparkle(p, c, 4.0, col);
        }
        SubjectTool::SmartBrushAdd | SubjectTool::SmartBrushSub => {
            // Paintbrush + small sparkle (edge-aware color brush)
            draw_paintbrush(p, Pos2::new(c.x - 1.2, c.y + 1.2), col, s);
            draw_sparkle(p, Pos2::new(c.x - 6.2, c.y - 4.2), 2.8, col);
            draw_sign_badge(p, r, tool == SubjectTool::SmartBrushAdd);
        }
        SubjectTool::BrushAdd => {
            draw_paintbrush(p, Pos2::new(c.x - 1.2, c.y + 1.2), col, s);
            draw_sign_badge(p, r, true);
        }
        SubjectTool::BrushSub => {
            draw_eraser(p, Pos2::new(c.x - 1.4, c.y + 0.8), col, s);
            draw_sign_badge(p, r, false);
        }
        SubjectTool::MagicAdd | SubjectTool::MagicSub => {
            // Diagonal wand shaft + 4-point star tip + twinkle dot
            p.line_segment(
                [Pos2::new(c.x - 6.6, c.y + 6.4), Pos2::new(c.x + 0.6, c.y - 0.8)],
                Stroke::new(2.0_f32, col),
            );
            draw_sparkle(p, Pos2::new(c.x + 1.4, c.y - 1.6), 4.0, col);
            p.circle_filled(Pos2::new(c.x - 5.2, c.y - 3.6), 1.2, col);
            draw_sign_badge(p, r, tool == SubjectTool::MagicAdd);
        }
        SubjectTool::RectAdd | SubjectTool::RectSub => {
            let b = Rect::from_center_size(Pos2::new(c.x - 1.6, c.y + 1.0), Vec2::new(11.6, 9.2));
            p.rect_stroke(b, 1.5, s, egui::StrokeKind::Inside);
            draw_sign_badge(p, r, tool == SubjectTool::RectAdd);
        }
        SubjectTool::EllipseAdd | SubjectTool::EllipseSub => {
            p.add(egui::Shape::ellipse_stroke(
                Pos2::new(c.x - 1.6, c.y + 1.0),
                Vec2::new(6.0, 4.5),
                s,
            ));
            draw_sign_badge(p, r, tool == SubjectTool::EllipseAdd);
        }
    }
}

pub fn draw(ctx: &egui::Context, theme: &Theme, state: &mut SubjectModal) -> SubjectAction {
    if !state.open {
        return SubjectAction::None;
    }
    let mut action = SubjectAction::None;
    let mut close = ctx.input(|i| i.key_pressed(Key::Escape));

    // Keyboard shortcuts (safe while modal is open)
    let can_edit_keys = !state.loading && state.has_valid_mask();
    let (ctrl_z, ctrl_y, shrink_key, grow_key, reset_view_key, alt_down, space_down) = ctx.input(|i| {
        let cmd = i.modifiers.command || i.modifiers.ctrl;
        let undo = cmd && i.key_pressed(Key::Z) && !i.modifiers.shift;
        let redo = cmd && (i.key_pressed(Key::Y) || (i.key_pressed(Key::Z) && i.modifiers.shift));
        let sk = i.key_pressed(Key::OpenBracket);
        let gk = i.key_pressed(Key::CloseBracket);
        let rv = i.key_pressed(Key::Num0);
        (undo, redo, sk, gk, rv, i.modifiers.alt, i.key_down(Key::Space))
    });
    if can_edit_keys {
        if ctrl_z && !state.undo_stack.is_empty() {
            state.undo();
        } else if ctrl_y && !state.redo_stack.is_empty() {
            state.redo();
        }
        if shrink_key {
            state.brush_size = (state.brush_size - 6.0).clamp(4.0, 180.0);
        }
        if grow_key {
            state.brush_size = (state.brush_size + 6.0).clamp(4.0, 180.0);
        }
        if reset_view_key {
            state.zoom = 1.0;
            state.pan = Vec2::ZERO;
        }
    }

    let screen = ctx.screen_rect();

    egui::Area::new(egui::Id::new("subject_modal_fs"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, theme.modal_bg);
            let _ = ui.allocate_exact_size(screen.size(), Sense::click());
            let inner_rect = screen.shrink2(Vec2::new(16.0, 12.0));
            ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(inner_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_clip_rect(inner_rect);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Edit Subject Selection")
                                .font(crate::theme::semibold_font(15.0))
                                .color(theme.text_primary),
                        );
                        if !state.image_path.is_empty() {
                            let base = std::path::Path::new(&state.image_path)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(&state.image_path);
                            widgets::truncated_badge_pill(ui, theme, base, 200.0, theme.text_muted);
                        }
                        let badge_text = if state.loading {
                            "Loading...".to_string()
                        } else if state.has_valid_mask() {
                            format!("{}% subject", state.coverage_pct())
                        } else {
                            "No mask".to_string()
                        };
                        widgets::badge_pill(ui, theme, &badge_text, theme.accent);
                        let (ai_txt, ai_col) = if let Some(ref _e) = state.sam_error {
                            ("AI Offline".to_string(), theme.coral)
                        } else if state.sam_loading {
                            ("AI Loading...".to_string(), theme.text_muted)
                        } else if state.sam_ready {
                            ("EdgeSAM Ready".to_string(), Color32::from_rgb(56, 200, 120))
                        } else {
                            ("AI Idle".to_string(), theme.text_muted)
                        };
                        widgets::badge_pill(ui, theme, &ai_txt, ai_col);
                        if (state.zoom - 1.0).abs() > 0.02 {
                            widgets::badge_pill(
                                ui,
                                theme,
                                &format!("{}%", (state.zoom * 100.0).round() as i32),
                                theme.text_muted,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::close_icon_button(ui, theme, 26.0).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    // Row 1: Primary Tools (crisp icons + universal English tooltips)
                    ui.horizontal_wrapped(|ui| {
                        let tool_defs: &[(SubjectTool, &str)] = &[
                            (
                                SubjectTool::SamAdd,
                                "+ Object (EdgeSAM AI): click an object to select the entire region cleanly.",
                            ),
                            (
                                SubjectTool::SamSub,
                                "- Object (EdgeSAM AI): click a region to exclude it cleanly from the mask.",
                            ),
                            (
                                SubjectTool::SamBox,
                                "Box Object (EdgeSAM AI): drag a box around an object to segment it accurately.",
                            ),
                            (
                                SubjectTool::SmartBrushAdd,
                                "+ Smart Brush (color): manual brush that stops at color edges. Unlike Object, it does not use AI — useful for quick touch-ups or offline use.",
                            ),
                            (
                                SubjectTool::SmartBrushSub,
                                "- Smart Brush (color): erase while respecting color edges (non-AI).",
                            ),
                            (
                                SubjectTool::BrushAdd,
                                "+ Brush: freehand brush to add to the mask.",
                            ),
                            (
                                SubjectTool::BrushSub,
                                "- Brush: freehand brush to erase from the mask.",
                            ),
                            (
                                SubjectTool::MagicAdd,
                                "+ Magic Wand: click a uniform color area to select connected matching pixels.",
                            ),
                            (
                                SubjectTool::MagicSub,
                                "- Magic Wand: click a uniform color area to remove connected matching pixels.",
                            ),
                            (
                                SubjectTool::RectAdd,
                                "+ Rectangle: drag to add a rectangular region.",
                            ),
                            (
                                SubjectTool::RectSub,
                                "- Rectangle: drag to remove a rectangular region.",
                            ),
                            (
                                SubjectTool::EllipseAdd,
                                "+ Ellipse: drag to add an elliptical region.",
                            ),
                            (
                                SubjectTool::EllipseSub,
                                "- Ellipse: drag to remove an elliptical region.",
                            ),
                        ];
                        for &(t, tip) in tool_defs {
                            let selected = state.tool == t;
                            if icon_button(
                                ui,
                                theme,
                                Vec2::new(30.0, 28.0),
                                selected,
                                true,
                                tip,
                                |p, r, c| draw_tool_icon(p, r, c, t),
                            )
                            .clicked()
                            {
                                state.tool = t;
                            }
                            if matches!(
                                t,
                                SubjectTool::SamBox
                                    | SubjectTool::SmartBrushSub
                                    | SubjectTool::BrushSub
                                    | SubjectTool::MagicSub
                            ) {
                                ui.add_space(4.0);
                            }
                        }
                        if !state.sam_points.is_empty()
                            && widgets::small_button(ui, theme, "Clear Pts", true).clicked()
                        {
                            state.sam_points.clear();
                        }
                    });
                    ui.add_space(4.0);

                    // Row 2: View mode + History + Quick mask refinements
                    ui.horizontal_wrapped(|ui| {
                        let can_edit = !state.loading && state.has_valid_mask();
                        let views = [
                            (MaskViewMode::Tint, "Tint"),
                            (MaskViewMode::Contour, "Edge"),
                            (MaskViewMode::MaskBW, "B/W"),
                            (MaskViewMode::Cutout, "Cutout"),
                        ];
                        let prev_view = state.view_mode;
                        widgets::segmented_control(ui, theme, "subj_view_seg", &views, &mut state.view_mode);
                        if state.view_mode != prev_view {
                            state.rebuild_overlay_full();
                        }
                        if widgets::small_button(ui, theme, if state.show_original { "Original ✓" } else { "Original" }, can_edit).clicked() {
                            state.show_original = !state.show_original;
                        }
                        if icon_button(
                            ui,
                            theme,
                            Vec2::new(28.0, 24.0),
                            false,
                            can_edit && !state.undo_stack.is_empty(),
                            "Undo (Ctrl+Z)",
                            |p, r, c| draw_undo_redo_icon(p, r, c, false),
                        )
                        .clicked()
                        {
                            state.undo();
                        }
                        if icon_button(
                            ui,
                            theme,
                            Vec2::new(28.0, 24.0),
                            false,
                            can_edit && !state.redo_stack.is_empty(),
                            "Redo (Ctrl+Y)",
                            |p, r, c| draw_undo_redo_icon(p, r, c, true),
                        )
                        .clicked()
                        {
                            state.redo();
                        }
                        if widgets::small_button(ui, theme, "Invert", can_edit).clicked() {
                            state.push_undo();
                            for v in &mut state.mask {
                                *v = 255 - *v;
                            }
                            state.rebuild_overlay_full();
                        }
                        if widgets::small_button(ui, theme, "Grow", can_edit).on_hover_text("Expand mask +2px").clicked() {
                            state.push_undo();
                            state.morph_dilate(2);
                        }
                        if widgets::small_button(ui, theme, "Shrink", can_edit).on_hover_text("Shrink mask -2px").clicked() {
                            state.push_undo();
                            state.morph_erode(2);
                        }
                        if widgets::small_button(ui, theme, "Close", can_edit).on_hover_text("Seal small holes & cracks without growing outer edge").clicked() {
                            state.push_undo();
                            state.morph_close(3);
                        }
                        if widgets::small_button(ui, theme, "Smooth", can_edit).on_hover_text("Smooth jagged mask edges").clicked() {
                            state.push_undo();
                            state.smooth_mask(2);
                        }
                        if widgets::small_button(ui, theme, "Largest", can_edit).on_hover_text("Keep only largest connected subject").clicked() {
                            state.push_undo();
                            state.keep_largest_component();
                        }
                        if widgets::small_button(ui, theme, "Fill Holes", can_edit).on_hover_text("Fill enclosed holes inside subject").clicked() {
                            state.push_undo();
                            state.fill_holes();
                        }
                        if widgets::small_button(ui, theme, "All", can_edit).clicked() {
                            state.push_undo();
                            state.mask.fill(255);
                            state.sam_points.clear();
                            state.rebuild_overlay_full();
                        }
                        if widgets::small_button(ui, theme, "Clear", can_edit).clicked() {
                            state.push_undo();
                            state.mask.fill(0);
                            state.sam_points.clear();
                            state.rebuild_overlay_full();
                        }
                        if (state.zoom - 1.0).abs() > 0.02 || state.pan.length_sq() > 1.0 {
                            if widgets::small_button(ui, theme, "Reset View", true).clicked() {
                                state.zoom = 1.0;
                                state.pan = Vec2::ZERO;
                            }
                        }
                    });
                    ui.add_space(4.0);

                    // Row 3: Sliders
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Slider::new(&mut state.brush_size, 4.0..=180.0).text("Brush"));
                        ui.add(egui::Slider::new(&mut state.smart_tolerance, 4.0..=80.0).text("Edge Tol"))
                            .on_hover_text("Color tolerance for Smart Brush & Magic Wand (start stroke on the object; lower = tighter edges)");
                        let mut fpx = state.feather_px as f32;
                        if ui.add(egui::Slider::new(&mut fpx, 0.0..=20.0).text("Feather")).changed() {
                            state.feather_px = fpx.round() as u32;
                        }
                        let mut pct = (state.overlay_opacity * 100.0).round();
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=90.0).suffix("%").text("Overlay"))
                            .changed()
                        {
                            state.overlay_opacity = (pct / 100.0).clamp(0.2, 0.9);
                            state.rebuild_overlay_full();
                        }
                    });
                    ui.add_space(6.0);

                    widgets::recessed_frame(theme).show(ui, |ui| {
                        let avail = Vec2::new(
                            ui.available_width().max(120.0),
                            (ui.available_height() - 62.0).max(120.0),
                        );
                        let (stage_rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
                        let painter = ui.painter().with_clip_rect(stage_rect);

                        // Handle scroll-wheel zoom anchored at cursor
                        if resp.hovered() {
                            let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                            if scroll_y.abs() > 0.1 {
                                let factor = (1.0 + scroll_y * 0.0025).clamp(0.8, 1.25);
                                let old_z = state.zoom;
                                let new_z = (old_z * factor).clamp(0.5, 8.0);
                                if let Some(hp) = resp.hover_pos() {
                                    let rel = hp - stage_rect.center() - state.pan;
                                    state.pan -= rel * (new_z / old_z - 1.0);
                                }
                                state.zoom = new_z;
                            }
                        }

                        // Pan with middle mouse or Space + drag
                        let panning = resp.dragged_by(PointerButton::Middle)
                            || (space_down && resp.dragged_by(PointerButton::Primary));
                        if panning {
                            state.pan += resp.drag_delta();
                        }

                        let img_rect = if let Some(tex) = &state.image_texture {
                            let s = tex.size_vec2();
                            let base_scale = (stage_rect.width() / s.x.max(1.0))
                                .min(stage_rect.height() / s.y.max(1.0));
                            let r = Rect::from_center_size(
                                stage_rect.center() + state.pan,
                                s * base_scale * state.zoom,
                            );
                            painter.image(
                                tex.id(),
                                r,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            r
                        } else {
                            stage_rect
                        };

                        let can_edit = !state.loading && state.has_valid_mask();
                        if !state.show_original {
                            if let Some(overlay_tex) = state.ensure_overlay(ctx) {
                                painter.image(
                                    overlay_tex.id(),
                                    img_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                        }

                        if state.loading {
                            painter.rect_filled(
                                stage_rect,
                                0.0,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                            );
                            painter.text(
                                stage_rect.center(),
                                Align2::CENTER_CENTER,
                                "Loading subject mask...",
                                crate::theme::semibold_font(14.0),
                                theme.text_primary,
                            );
                        } else if let Some(err) = &state.error {
                            painter.rect_filled(
                                stage_rect,
                                0.0,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 155),
                            );
                            painter.text(
                                stage_rect.center(),
                                Align2::CENTER_CENTER,
                                err,
                                crate::theme::semibold_font(13.0),
                                theme.coral,
                            );
                        }

                        if can_edit && !panning {
                            let (mw, mh) = (state.mask_w as f32, state.mask_h as f32);
                            let to_px = |p: Pos2| -> [i32; 2] {
                                [
                                    (((p.x - img_rect.left()) / img_rect.width().max(1.0)) * mw).round() as i32,
                                    (((p.y - img_rect.top()) / img_rect.height().max(1.0)) * mh).round() as i32,
                                ]
                            };

                            // Alt temporarily flips Add <-> Subtract
                            let is_add = if alt_down { !state.tool.is_add() } else { state.tool.is_add() };
                            let val = if is_add { 255u8 } else { 0u8 };
                            let radius = state.brush_size * 0.5;
                            let primary_drag_start = resp.drag_started_by(PointerButton::Primary);
                            let primary_dragged = resp.dragged_by(PointerButton::Primary);
                            let primary_clicked = resp.clicked_by(PointerButton::Primary);

                            if primary_drag_start {
                                let origin = ctx
                                    .input(|i| i.pointer.press_origin())
                                    .or_else(|| resp.interact_pointer_pos());
                                if let Some(p) = origin {
                                    let px = to_px(p);
                                    if state.tool.is_smart_brush() {
                                        state.ensure_source_rgb();
                                        state.smart_seed_rgb = state.sample_seed_rgb(px[0], px[1], 2);
                                        state.smart_fg_samples.clear();
                                        state.smart_stroke_bbox = None;
                                        state.smart_stroke_mask.clear();
                                        state.smart_stroke_backup.clear();
                                    } else {
                                        state.smart_seed_rgb = None;
                                        state.smart_fg_samples.clear();
                                        state.smart_stroke_bbox = None;
                                        state.smart_stroke_mask.clear();
                                        state.smart_stroke_backup.clear();
                                    }
                                    if state.tool.is_sam_click() {
                                        let nx = ((p.x - img_rect.left()) / img_rect.width().max(1.0)).clamp(0.0, 1.0);
                                        let ny = ((p.y - img_rect.top()) / img_rect.height().max(1.0)).clamp(0.0, 1.0);
                                        let lbl = if is_add { 1.0 } else { 0.0 };
                                        state.sam_points.push(SamPromptPt { x: nx, y: ny, label: lbl });
                                        state.sam_loading = true;
                                        action = SubjectAction::SamPredict {
                                            path: state.image_path.clone(),
                                            points: state.sam_points.clone(),
                                            mask_w: state.mask_w,
                                            mask_h: state.mask_h,
                                        };
                                    } else if state.tool.is_magic() {
                                        state.ensure_source_rgb();
                                        state.push_undo();
                                        state.magic_flood_fill(px[0], px[1], val, state.smart_tolerance);
                                    } else if state.tool.is_brush_like() {
                                        state.push_undo();
                                        if state.tool.is_smart_brush() {
                                            state.paint_smart_stroke_circle(px[0], px[1], radius, val);
                                        } else {
                                            state.paint_circle(px[0], px[1], radius, val);
                                        }
                                        state.last_pt = Some(px);
                                    } else if state.tool.is_shape() {
                                        if state.tool != SubjectTool::SamBox {
                                            state.push_undo();
                                        }
                                        state.drag_start = Some(px);
                                        state.drag_curr = Some(px);
                                    }
                                }
                            } else if primary_clicked {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    let px = to_px(p);
                                    if state.tool.is_sam_click() {
                                        let nx = ((p.x - img_rect.left()) / img_rect.width().max(1.0)).clamp(0.0, 1.0);
                                        let ny = ((p.y - img_rect.top()) / img_rect.height().max(1.0)).clamp(0.0, 1.0);
                                        let lbl = if is_add { 1.0 } else { 0.0 };
                                        state.sam_points.push(SamPromptPt { x: nx, y: ny, label: lbl });
                                        state.sam_loading = true;
                                        action = SubjectAction::SamPredict {
                                            path: state.image_path.clone(),
                                            points: state.sam_points.clone(),
                                            mask_w: state.mask_w,
                                            mask_h: state.mask_h,
                                        };
                                    } else if state.tool.is_magic() {
                                        state.ensure_source_rgb();
                                        state.push_undo();
                                        state.magic_flood_fill(px[0], px[1], val, state.smart_tolerance);
                                    } else if state.tool.is_brush_like() {
                                        let _seed = if state.tool.is_smart_brush() {
                                            state.ensure_source_rgb();
                                            state.sample_seed_rgb(px[0], px[1], 2)
                                        } else {
                                            None
                                        };
                                        state.push_undo();
                                        if state.tool.is_smart_brush() {
                                            state.smart_fg_samples.clear();
                                            state.smart_stroke_bbox = None;
                                            state.smart_stroke_mask.clear();
                                            state.smart_stroke_backup.clear();
                                            state.paint_smart_stroke_circle(px[0], px[1], radius, val);
                                            if state.sam_ready {
                                                if let Some(pts) = state.build_smart_stroke_sam_prompts() {
                                                    state.sam_loading = true;
                                                    action = SubjectAction::SamPredict {
                                                        path: state.image_path.clone(),
                                                        points: pts,
                                                        mask_w: state.mask_w,
                                                        mask_h: state.mask_h,
                                                    };
                                                }
                                            } else {
                                                state.finalize_smart_stroke();
                                            }
                                            state.smart_fg_samples.clear();
                                        } else {
                                            state.paint_circle(px[0], px[1], radius, val);
                                        }
                                    }
                                }
                            }

                            if primary_dragged && !primary_drag_start {
                                if state.tool.is_brush_like() {
                                    let mut points: Vec<Pos2> = ctx.input(|i| {
                                        i.events
                                            .iter()
                                            .filter_map(|ev| match ev {
                                                Event::PointerMoved(pos) => Some(*pos),
                                                _ => None,
                                            })
                                            .collect()
                                    });
                                    if let Some(p) = resp.interact_pointer_pos() {
                                        points.push(p);
                                    }
                                    let seed = state.smart_seed_rgb;
                                    for p in points {
                                        let px = to_px(p);
                                        let from = state.last_pt.unwrap_or(px);
                                        if state.tool.is_smart_brush() {
                                            state.paint_smart_stroke_line(from, px, radius, val);
                                        } else {
                                            state.paint_line(from, px, radius, val, seed);
                                        }
                                        state.last_pt = Some(px);
                                    }
                                } else if state.tool.is_shape() {
                                    if let Some(p) = resp.interact_pointer_pos() {
                                        state.drag_curr = Some(to_px(p));
                                    }
                                }
                            }

                            if resp.drag_stopped() {
                                if let (Some(a), Some(b)) = (state.drag_start.take(), state.drag_curr.take()) {
                                    if state.tool == SubjectTool::SamBox {
                                        let x0 = (a[0].min(b[0]) as f32 / mw.max(1.0)).clamp(0.0, 1.0);
                                        let y0 = (a[1].min(b[1]) as f32 / mh.max(1.0)).clamp(0.0, 1.0);
                                        let x1 = (a[0].max(b[0]) as f32 / mw.max(1.0)).clamp(0.0, 1.0);
                                        let y1 = (a[1].max(b[1]) as f32 / mh.max(1.0)).clamp(0.0, 1.0);
                                        if (x1 - x0) > 0.01 && (y1 - y0) > 0.01 {
                                            state.sam_points.clear();
                                            state.sam_points.push(SamPromptPt { x: x0, y: y0, label: 2.0 });
                                            state.sam_points.push(SamPromptPt { x: x1, y: y1, label: 3.0 });
                                            state.sam_loading = true;
                                            action = SubjectAction::SamPredict {
                                                path: state.image_path.clone(),
                                                points: state.sam_points.clone(),
                                                mask_w: state.mask_w,
                                                mask_h: state.mask_h,
                                            };
                                        }
                                    } else if state.tool.is_ellipse() {
                                        state.paint_ellipse(a, b, val);
                                    } else {
                                        state.paint_rect(a, b, val);
                                    }
                                }
                                if state.smart_stroke_bbox.is_some() {
                                    if state.sam_ready {
                                        if let Some(pts) = state.build_smart_stroke_sam_prompts() {
                                            state.sam_loading = true;
                                            action = SubjectAction::SamPredict {
                                                path: state.image_path.clone(),
                                                points: pts,
                                                mask_w: state.mask_w,
                                                mask_h: state.mask_h,
                                            };
                                        }
                                    } else {
                                        state.finalize_smart_stroke();
                                    }
                                }
                                state.last_pt = None;
                                state.smart_seed_rgb = None;
                                state.smart_fg_samples.clear();
                            }

                            // Draw EdgeSAM prompt points/box markers
                            if !state.sam_points.is_empty() {
                                let mut box_tl: Option<Pos2> = None;
                                for pt in &state.sam_points {
                                    let sp = Pos2::new(
                                        img_rect.left() + pt.x * img_rect.width(),
                                        img_rect.top() + pt.y * img_rect.height(),
                                    );
                                    if pt.label == 2.0 {
                                        box_tl = Some(sp);
                                    } else if pt.label == 3.0 {
                                        if let Some(tl) = box_tl.take() {
                                            painter.rect_stroke(
                                                Rect::from_two_pos(tl, sp),
                                                0.0,
                                                Stroke::new(2.0_f32, Color32::from_rgb(56, 220, 130)),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                    } else {
                                        let col = if pt.label > 0.5 {
                                            Color32::from_rgb(56, 220, 130)
                                        } else {
                                            Color32::from_rgb(255, 85, 85)
                                        };
                                        painter.circle_filled(sp, 5.5, col);
                                        painter.circle_stroke(sp, 5.5, Stroke::new(1.5_f32, Color32::WHITE));
                                    }
                                }
                            }

                            // Live shape outline
                            if let (Some(a), Some(b)) = (state.drag_start, state.drag_curr) {
                                let to_scr = |pt: [i32; 2]| {
                                    Pos2::new(
                                        img_rect.left() + pt[0] as f32 / mw * img_rect.width(),
                                        img_rect.top() + pt[1] as f32 / mh * img_rect.height(),
                                    )
                                };
                                let shape_rect = Rect::from_two_pos(to_scr(a), to_scr(b));
                                let ring_col = if is_add { theme.accent } else { theme.coral };
                                if state.tool.is_ellipse() {
                                    painter.add(egui::Shape::ellipse_stroke(
                                        shape_rect.center(),
                                        shape_rect.size() * 0.5,
                                        Stroke::new(2.0_f32, ring_col),
                                    ));
                                } else {
                                    painter.rect_stroke(
                                        shape_rect,
                                        0.0,
                                        Stroke::new(2.0_f32, ring_col),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }

                            // Brush cursor ring preview
                            if state.tool.is_brush_like() {
                                if let Some(pos) = resp.hover_pos() {
                                    if img_rect.contains(pos) {
                                        let scr_r = (radius / mw * img_rect.width()).max(3.0);
                                        let ring_col = if is_add {
                                            if state.tool.is_smart_brush() {
                                                Color32::from_rgb(70, 220, 255)
                                            } else {
                                                theme.accent
                                            }
                                        } else {
                                            theme.coral
                                        };
                                        painter.circle_stroke(pos, scr_r, Stroke::new(1.5_f32, ring_col));
                                        if state.tool.is_smart_brush() {
                                            painter.circle_filled(pos, 2.0, ring_col);
                                        }
                                    }
                                }
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let can_edit = !state.loading && state.has_valid_mask();
                        let has_path = !state.image_path.is_empty();
                        if widgets::small_button(ui, theme, "Redetect", !state.loading && has_path).clicked() {
                            action = SubjectAction::Redetect(state.image_path.clone());
                        }
                        if widgets::small_button(ui, theme, "Reset Auto", !state.loading && has_path).clicked() {
                            action = SubjectAction::Reset(state.image_path.clone());
                        }
                        let dims_txt = if state.has_valid_mask() {
                            format!("{}×{}", state.mask_w, state.mask_h)
                        } else {
                            "—".to_string()
                        };
                        ui.label(
                            RichText::new(dims_txt)
                                .monospace()
                                .size(11.0)
                                .color(theme.text_muted),
                        );
                        ui.label(
                            RichText::new("Scroll: zoom · Space/Middle: pan · Alt: flip +/- · [ ]: brush · Ctrl+Z/Y")
                                .size(10.5)
                                .color(theme.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::primary_button(ui, theme, "Save Mask", can_edit && has_path).clicked() {
                                let mut rgba = Vec::with_capacity(state.mask.len() * 4);
                                for &m in &state.mask {
                                    rgba.extend_from_slice(&[m, m, m, 255]);
                                }
                                if let Ok(url) = image_util::encode_rgba_png_data_url(
                                    state.mask_w,
                                    state.mask_h,
                                    &rgba,
                                ) {
                                    action = SubjectAction::Save {
                                        path: state.image_path.clone(),
                                        mask_data_url: url,
                                        feather_px: state.feather_px,
                                    };
                                    close = true;
                                }
                            }
                            if widgets::secondary_button(ui, theme, "Cancel", true).clicked() {
                                close = true;
                            }
                        });
                    });
                },
            );
        });

    if close {
        state.open = false;
        state.loading = false;
        state.error = None;
        state.image_texture = None;
        state.overlay_tex = None;
        state.source_rgb.clear();
        state.source_rgb_key.clear();
        state.undo_stack.clear();
        state.redo_stack.clear();
        state.drag_start = None;
        state.drag_curr = None;
        state.last_pt = None;
        state.smart_seed_rgb = None;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_for_image_is_safe_before_mask_loads() {
        let mut modal = SubjectModal::default();
        modal.open_for_image("C:/img.png".to_string(), None);

        assert!(modal.open);
        assert!(modal.loading);
        assert!(modal.error.is_none());
        assert!(!modal.has_valid_mask());
        assert_eq!(modal.coverage_pct(), 0);

        modal.push_undo();
        assert!(modal.undo_stack.is_empty());
        modal.paint_circle(10, 10, 8.0, 0);
        modal.paint_rect([0, 0], [20, 20], 0);
        modal.paint_ellipse([0, 0], [20, 20], 0);
        modal.rebuild_overlay_full();

        let ctx = egui::Context::default();
        assert!(modal.ensure_overlay(&ctx).is_none());
    }

    #[test]
    fn load_mask_and_error_transitions() {
        let mut modal = SubjectModal::default();
        modal.open_for_image("C:/img.png".to_string(), None);

        assert!(!modal.load_mask_from_data_url("data:image/png;base64,!!!"));
        assert!(!modal.has_valid_mask());

        modal.set_error("boom".to_string());
        assert!(!modal.loading);
        assert_eq!(modal.error.as_deref(), Some("boom"));

        let rgba = vec![255u8; 4 * 4 * 4];
        let url = image_util::encode_rgba_png_data_url(4, 4, &rgba).expect("encode mask");
        modal.set_loading(true);
        assert!(modal.load_mask_from_data_url(&url));
        assert!(!modal.loading);
        assert!(modal.error.is_none());
        assert!(modal.has_valid_mask());
        assert_eq!(modal.coverage_pct(), 100);

        modal.push_undo();
        modal.paint_rect([0, 0], [1, 1], 0);
        assert_eq!(modal.undo_stack.len(), 1);
        assert_eq!(modal.coverage_pct(), 75);
    }

    #[test]
    fn morph_and_cleanup_tools_work() {
        let mut modal = SubjectModal::default();
        modal.mask_w = 16;
        modal.mask_h = 16;
        modal.mask = vec![0u8; 16 * 16];
        modal.overlay_rgba = vec![Color32::TRANSPARENT; 16 * 16];
        // Main blob 6x6
        for y in 2..8 {
            for x in 2..8 {
                modal.mask[y * 16 + x] = 255;
            }
        }
        // Hole inside blob
        modal.mask[5 * 16 + 5] = 0;
        // Stray speck
        modal.mask[14 * 16 + 14] = 255;

        modal.fill_holes();
        assert_eq!(modal.mask[5 * 16 + 5], 255);

        modal.keep_largest_component();
        assert_eq!(modal.mask[14 * 16 + 14], 0);
        assert_eq!(modal.mask[4 * 16 + 4], 255);

        modal.morph_dilate(1);
        assert_eq!(modal.mask[1 * 16 + 4], 255);
        modal.morph_erode(1);
        assert_eq!(modal.mask[1 * 16 + 4], 0);
    }

    #[test]
    fn smart_brush_and_magic_wand_respect_object_edges() {
        let mut modal = SubjectModal::default();
        modal.mask_w = 8;
        modal.mask_h = 8;
        modal.mask = vec![0u8; 64];
        modal.overlay_rgba = vec![Color32::TRANSPARENT; 64];
        // Left half red object, right half blue background
        modal.source_rgb = (0..64)
            .map(|i| if (i % 8) < 4 { [220, 40, 40] } else { [30, 80, 220] })
            .collect();

        modal.paint_smart_circle(2, 4, 4.0, 255, [220.0, 40.0, 40.0]);
        assert!(modal.mask[4 * 8 + 2] > 200);
        assert_eq!(modal.mask[4 * 8 + 5], 0);

        modal.mask.fill(0);
        modal.magic_flood_fill(1, 1, 255, 25.0);
        assert_eq!(modal.coverage_pct(), 50);

        // Adaptive per-dab color + no disconnected speckles across strong boundary
        modal.mask.fill(0);
        modal.source_rgb = (0..64)
            .map(|i| {
                let x = i % 8;
                if x < 2 {
                    [20, 20, 20] // dark part of subject
                } else if x < 4 {
                    [240, 240, 240] // bright wall / barrier
                } else {
                    [20, 20, 20] // disconnected dark background speck
                }
            })
            .collect();
        // Stroke seed lock: drifting onto a different background color must NOT hijack the brush
        modal.mask.fill(0);
        modal.source_rgb = (0..64)
            .map(|i| if (i % 8) < 4 { [220, 40, 40] } else { [120, 120, 120] })
            .collect();
        modal.paint_smart_circle(6, 4, 3.0, 255, [220.0, 40.0, 40.0]);
        assert_eq!(modal.mask[4 * 8 + 6], 0);
        assert_eq!(modal.mask[4 * 8 + 1], 0);
    }
}
