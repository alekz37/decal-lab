use crate::image_util;
use crate::theme::Theme;
use crate::widgets;
use egui::{Align2, Color32, ColorImage, Event, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SubjectTool {
    BrushAdd,
    BrushSub,
    RectAdd,
    RectSub,
    EllipseAdd,
    EllipseSub,
}

pub struct SubjectModal {
    pub open: bool,
    pub image_path: String,
    pub image_texture: Option<TextureHandle>,
    pub mask_w: u32,
    pub mask_h: u32,
    pub mask: Vec<u8>, // 0..=255 grayscale
    overlay_rgba: Vec<Color32>,
    full_dirty: bool,
    dirty_rect: Option<[usize; 4]>, // [min_x, min_y, max_x, max_y] inclusive
    pub overlay_tex: Option<TextureHandle>,
    pub loading: bool,
    pub error: Option<String>,
    pub tool: SubjectTool,
    pub brush_size: f32,
    pub feather_px: u32,
    pub overlay_opacity: f32, // 0.2..=0.9
    pub undo_stack: Vec<Vec<u8>>,
    pub redo_stack: Vec<Vec<u8>>,
    drag_start: Option<[i32; 2]>,
    drag_curr: Option<[i32; 2]>,
    last_pt: Option<[i32; 2]>,
}

fn mask_to_overlay_color(m: u8, opacity: f32) -> Color32 {
    let op = opacity.clamp(0.2, 0.9);
    if m > 127 {
        Color32::from_rgba_unmultiplied(10, 132, 255, (op * 125.0).round() as u8)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, (op * 230.0).round() as u8)
    }
}

impl Default for SubjectModal {
    fn default() -> Self {
        let mask = vec![255u8; 256 * 256];
        let opacity = 0.55_f32;
        let overlay_rgba = mask
            .iter()
            .map(|&m| mask_to_overlay_color(m, opacity))
            .collect();
        Self {
            open: false,
            image_path: String::new(),
            image_texture: None,
            mask_w: 256,
            mask_h: 256,
            mask,
            overlay_rgba,
            full_dirty: true,
            dirty_rect: None,
            overlay_tex: None,
            loading: false,
            error: None,
            tool: SubjectTool::BrushAdd,
            brush_size: 32.0,
            feather_px: 4,
            overlay_opacity: opacity,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            drag_start: None,
            drag_curr: None,
            last_pt: None,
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
        self.overlay_rgba.clear();
        self.overlay_tex = None;
        self.loading = true;
        self.error = None;
        self.full_dirty = false;
        self.dirty_rect = None;
        self.drag_start = None;
        self.drag_curr = None;
        self.last_pt = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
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
        }
    }

    pub fn set_error(&mut self, msg: String) {
        self.loading = false;
        self.error = Some(msg);
        self.drag_start = None;
        self.drag_curr = None;
        self.last_pt = None;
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
        let op = self.overlay_opacity;
        self.overlay_rgba = self.mask.iter().map(|&m| mask_to_overlay_color(m, op)).collect();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.drag_start = None;
        self.drag_curr = None;
        self.last_pt = None;
        self.loading = false;
        self.error = None;
        self.full_dirty = true;
        self.dirty_rect = None;
        true
    }

    fn rebuild_overlay_full(&mut self) {
        if self.mask.is_empty() || self.mask_w == 0 || self.mask_h == 0 {
            self.overlay_rgba.clear();
            self.full_dirty = false;
            self.dirty_rect = None;
            return;
        }
        if self.overlay_rgba.len() != self.mask.len() {
            self.overlay_rgba.resize(self.mask.len(), Color32::TRANSPARENT);
        }
        let op = self.overlay_opacity;
        for (dst, &m) in self.overlay_rgba.iter_mut().zip(self.mask.iter()) {
            *dst = mask_to_overlay_color(m, op);
        }
        self.full_dirty = true;
        self.dirty_rect = None;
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
        if self.undo_stack.len() >= 20 {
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
        let col = mask_to_overlay_color(val, self.overlay_opacity);
        let w = self.mask_w as usize;
        for y in y0..=y1 {
            let dy = y - cy;
            let row = y as usize * w;
            for x in x0..=x1 {
                let dx = x - cx;
                if (dx * dx + dy * dy) as f32 <= r2 {
                    let idx = row + x as usize;
                    self.mask[idx] = val;
                    self.overlay_rgba[idx] = col;
                }
            }
        }
        self.mark_dirty(x0 as usize, y0 as usize, x1 as usize, y1 as usize);
    }

    /// Continuous interpolated brush segment — prevents skipping points on fast mouse motion.
    fn paint_line(&mut self, a: [i32; 2], b: [i32; 2], r: f32, val: u8) {
        let dx = (b[0] - a[0]) as f32;
        let dy = (b[1] - a[1]) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (r * 0.25).max(1.0);
        let steps = (dist / step).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = (a[0] as f32 + dx * t).round() as i32;
            let y = (a[1] as f32 + dy * t).round() as i32;
            self.paint_circle(x, y, r, val);
        }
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
        let col = mask_to_overlay_color(val, self.overlay_opacity);
        let w = self.mask_w as usize;
        for y in y0..=y1 {
            let row = y as usize * w;
            for x in x0..=x1 {
                let idx = row + x as usize;
                self.mask[idx] = val;
                self.overlay_rgba[idx] = col;
            }
        }
        self.mark_dirty(x0 as usize, y0 as usize, x1 as usize, y1 as usize);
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
        let col = mask_to_overlay_color(val, self.overlay_opacity);
        let w = self.mask_w as usize;
        let inv_rx2 = 1.0 / (rx * rx);
        let inv_ry2 = 1.0 / (ry * ry);
        for y in y0..=y1 {
            let dy = y as f32 - cy;
            let row = y as usize * w;
            for x in x0..=x1 {
                let dx = x as f32 - cx;
                if dx * dx * inv_rx2 + dy * dy * inv_ry2 <= 1.0 {
                    let idx = row + x as usize;
                    self.mask[idx] = val;
                    self.overlay_rgba[idx] = col;
                }
            }
        }
        self.mark_dirty(x0 as usize, y0 as usize, x1 as usize, y1 as usize);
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
    Save {
        path: String,
        mask_data_url: String,
        feather_px: u32,
    },
}

pub fn draw(ctx: &egui::Context, theme: &Theme, state: &mut SubjectModal) -> SubjectAction {
    if !state.open {
        return SubjectAction::None;
    }
    let mut action = SubjectAction::None;
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));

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
                    widgets::truncated_badge_pill(ui, theme, base, 220.0, theme.text_muted);
                }
                let badge_text = if state.loading {
                    "Loading...".to_string()
                } else if state.has_valid_mask() {
                    format!("{}% subject", state.coverage_pct())
                } else {
                    "No mask".to_string()
                };
                widgets::badge_pill(
                    ui,
                    theme,
                    &badge_text,
                    theme.accent,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::close_icon_button(ui, theme, 26.0).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let tools = [
                    (SubjectTool::BrushAdd, "+ Subject"),
                    (SubjectTool::BrushSub, "- Background"),
                    (SubjectTool::RectAdd, "+ Rect"),
                    (SubjectTool::RectSub, "- Rect"),
                    (SubjectTool::EllipseAdd, "+ Ellipse"),
                    (SubjectTool::EllipseSub, "- Ellipse"),
                ];
                widgets::segmented_control(ui, theme, "subj_tool_seg", &tools, &mut state.tool);
                let can_edit = !state.loading && state.has_valid_mask();
                if widgets::small_button(ui, theme, "Undo", can_edit && !state.undo_stack.is_empty()).clicked() {
                    if let Some(prev) = state.undo_stack.pop() {
                        state.redo_stack.push(state.mask.clone());
                        state.mask = prev;
                        state.rebuild_overlay_full();
                    }
                }
                if widgets::small_button(ui, theme, "Redo", can_edit && !state.redo_stack.is_empty()).clicked() {
                    if let Some(next) = state.redo_stack.pop() {
                        state.undo_stack.push(state.mask.clone());
                        state.mask = next;
                        state.rebuild_overlay_full();
                    }
                }
                if widgets::small_button(ui, theme, "Invert", can_edit).clicked() {
                    state.push_undo();
                    for v in &mut state.mask {
                        *v = 255 - *v;
                    }
                    state.rebuild_overlay_full();
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Slider::new(&mut state.brush_size, 4.0..=120.0).text("Brush"));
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

                let img_rect = if let Some(tex) = &state.image_texture {
                    let s = tex.size_vec2();
                    let scale = (stage_rect.width() / s.x.max(1.0))
                        .min(stage_rect.height() / s.y.max(1.0));
                    let r = Rect::from_center_size(stage_rect.center(), s * scale);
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
                if let Some(overlay_tex) = state.ensure_overlay(ctx) {
                    painter.image(
                        overlay_tex.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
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

                if can_edit {
                let (mw, mh) = (state.mask_w as f32, state.mask_h as f32);
                let to_px = |p: Pos2| -> [i32; 2] {
                    [
                        (((p.x - img_rect.left()) / img_rect.width().max(1.0)) * mw).round() as i32,
                        (((p.y - img_rect.top()) / img_rect.height().max(1.0)) * mh).round() as i32,
                    ]
                };

                let val = match state.tool {
                    SubjectTool::BrushAdd | SubjectTool::RectAdd | SubjectTool::EllipseAdd => 255u8,
                    SubjectTool::BrushSub | SubjectTool::RectSub | SubjectTool::EllipseSub => 0u8,
                };
                let radius = state.brush_size * 0.5;

                let just_started_drag = resp.drag_started();
                if just_started_drag {
                    let origin = ctx
                        .input(|i| i.pointer.press_origin())
                        .or_else(|| resp.interact_pointer_pos());
                    if let Some(p) = origin {
                        let px = to_px(p);
                        state.push_undo();
                        match state.tool {
                            SubjectTool::BrushAdd | SubjectTool::BrushSub => {
                                state.paint_circle(px[0], px[1], radius, val);
                                state.last_pt = Some(px);
                            }
                            SubjectTool::RectAdd
                            | SubjectTool::RectSub
                            | SubjectTool::EllipseAdd
                            | SubjectTool::EllipseSub => {
                                state.drag_start = Some(px);
                                state.drag_curr = Some(px);
                            }
                        }
                    }
                } else if resp.clicked() {
                    if matches!(state.tool, SubjectTool::BrushAdd | SubjectTool::BrushSub) {
                        if let Some(p) = resp.interact_pointer_pos() {
                            let px = to_px(p);
                            state.push_undo();
                            state.paint_circle(px[0], px[1], radius, val);
                        }
                    }
                }
                if resp.dragged() && !just_started_drag {
                    match state.tool {
                        SubjectTool::BrushAdd | SubjectTool::BrushSub => {
                            // Collect ALL raw PointerMoved events in this frame for zero skipped dots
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
                            for p in points {
                                let px = to_px(p);
                                let from = state.last_pt.unwrap_or(px);
                                state.paint_line(from, px, radius, val);
                                state.last_pt = Some(px);
                            }
                        }
                        SubjectTool::RectAdd
                        | SubjectTool::RectSub
                        | SubjectTool::EllipseAdd
                        | SubjectTool::EllipseSub => {
                            if let Some(p) = resp.interact_pointer_pos() {
                                state.drag_curr = Some(to_px(p));
                            }
                        }
                    }
                }
                if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (state.drag_start.take(), state.drag_curr.take()) {
                        match state.tool {
                            SubjectTool::EllipseAdd | SubjectTool::EllipseSub => {
                                state.paint_ellipse(a, b, val);
                            }
                            _ => state.paint_rect(a, b, val),
                        }
                    }
                    state.last_pt = None;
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
                    let ring_col = if val > 127 { theme.accent } else { theme.coral };
                    match state.tool {
                        SubjectTool::EllipseAdd | SubjectTool::EllipseSub => {
                            painter.add(egui::Shape::ellipse_stroke(
                                shape_rect.center(),
                                shape_rect.size() * 0.5,
                                Stroke::new(2.0_f32, ring_col),
                            ));
                        }
                        _ => {
                            painter.rect_stroke(
                                shape_rect,
                                0.0,
                                Stroke::new(2.0_f32, ring_col),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                }

                // Brush cursor ring preview
                if matches!(state.tool, SubjectTool::BrushAdd | SubjectTool::BrushSub) {
                    if let Some(pos) = resp.hover_pos() {
                        if img_rect.contains(pos) {
                            let scr_r = (radius / mw * img_rect.width()).max(3.0);
                            let ring_col = if val > 127 { theme.accent } else { theme.coral };
                            painter.circle_stroke(pos, scr_r, Stroke::new(1.5_f32, ring_col));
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
        state.undo_stack.clear();
        state.redo_stack.clear();
        state.drag_start = None;
        state.drag_curr = None;
        state.last_pt = None;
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

        // Must not panic or push empty undo snapshots before a mask arrives.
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

        // Invalid data URL must fail cleanly without clearing loading state into garbage.
        assert!(!modal.load_mask_from_data_url("data:image/png;base64,!!!"));
        assert!(!modal.has_valid_mask());

        modal.set_error("boom".to_string());
        assert!(!modal.loading);
        assert_eq!(modal.error.as_deref(), Some("boom"));

        // Valid 4x4 PNG mask clears error & loading and enables painting + undo.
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
}
