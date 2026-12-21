use crate::image_util;
use crate::theme::{Theme, SHELL_GAP, SPLIT_GAP};
use crate::widgets;
use egui::{Color32, ColorImage, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DrawTool {
    Brush,
    Eraser,
    Line,
    Rect,
    Ellipse,
    Fill,
}

pub struct DrawState {
    pub width: u32,
    pub height: u32,
    pub resize_w: String,
    pub resize_h: String,
    pub pixels: Vec<u8>, // RGBA
    pub dirty: bool,
    pub texture: Option<TextureHandle>,

    pub tool: DrawTool,
    pub color: [u8; 4],
    pub brush_size: f32,
    pub undo_stack: Vec<(u32, u32, Vec<u8>)>,
    pub redo_stack: Vec<(u32, u32, Vec<u8>)>,

    pub drag_start: Option<[i32; 2]>,
    pub drag_curr: Option<[i32; 2]>,
    pub last_pt: Option<[i32; 2]>,

    pub ref_texture: Option<TextureHandle>,
    pub ref_opacity: f32,
    pub add_to_generate: bool,
    pub filename: String,
}

impl Default for DrawState {
    fn default() -> Self {
        let w = 1024u32;
        let h = 1024u32;
        Self {
            width: w,
            height: h,
            resize_w: w.to_string(),
            resize_h: h.to_string(),
            pixels: vec![0u8; (w * h * 4) as usize],
            dirty: true,
            texture: None,
            tool: DrawTool::Brush,
            color: [255, 255, 255, 255],
            brush_size: 12.0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            drag_start: None,
            drag_curr: None,
            last_pt: None,
            ref_texture: None,
            ref_opacity: 0.45,
            add_to_generate: true,
            filename: String::new(),
        }
    }
}

impl DrawState {
    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 25 {
            self.undo_stack.remove(0);
        }
        self.undo_stack
            .push((self.width, self.height, self.pixels.clone()));
        self.redo_stack.clear();
    }

    fn restore(&mut self, w: u32, h: u32, px: Vec<u8>) {
        self.width = w;
        self.height = h;
        self.resize_w = w.to_string();
        self.resize_h = h.to_string();
        self.pixels = px;
        self.dirty = true;
    }

    fn undo(&mut self) {
        if let Some((w, h, prev)) = self.undo_stack.pop() {
            self.redo_stack
                .push((self.width, self.height, self.pixels.clone()));
            self.restore(w, h, prev);
        }
    }

    fn redo(&mut self) {
        if let Some((w, h, next)) = self.redo_stack.pop() {
            self.undo_stack
                .push((self.width, self.height, self.pixels.clone()));
            self.restore(w, h, next);
        }
    }

    fn resize_canvas(&mut self, w: u32, h: u32) {
        let w = w.clamp(64, 2048);
        let h = h.clamp(64, 2048);
        if w == self.width && h == self.height {
            self.resize_w = w.to_string();
            self.resize_h = h.to_string();
            return;
        }
        self.push_undo();
        let old_w = self.width as usize;
        let old_h = self.height as usize;
        let new_w = w as usize;
        let new_h = h as usize;
        let mut next = vec![0u8; new_w * new_h * 4];
        let copy_w = old_w.min(new_w) * 4;
        let copy_h = old_h.min(new_h);
        for y in 0..copy_h {
            let src_start = y * old_w * 4;
            let dst_start = y * new_w * 4;
            if src_start + copy_w <= self.pixels.len() && dst_start + copy_w <= next.len() {
                next[dst_start..dst_start + copy_w]
                    .copy_from_slice(&self.pixels[src_start..src_start + copy_w]);
            }
        }
        self.width = w;
        self.height = h;
        self.resize_w = w.to_string();
        self.resize_h = h.to_string();
        self.pixels = next;
        self.dirty = true;
    }

    fn clear(&mut self) {
        self.push_undo();
        self.pixels.fill(0);
        self.dirty = true;
    }

    fn blend_px(&mut self, x: i32, y: i32, rgba: [u8; 4], erase: bool) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
        if erase {
            self.pixels[idx] = 0;
            self.pixels[idx + 1] = 0;
            self.pixels[idx + 2] = 0;
            self.pixels[idx + 3] = 0;
            return;
        }
        let sa = rgba[3] as f32 / 255.0;
        let da = self.pixels[idx + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0001 {
            return;
        }
        for c in 0..3 {
            let sc = rgba[c] as f32 / 255.0;
            let dc = self.pixels[idx + c] as f32 / 255.0;
            let out_c = (sc * sa + dc * da * (1.0 - sa)) / out_a;
            self.pixels[idx + c] = (out_c.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        self.pixels[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    fn stamp_circle(&mut self, cx: i32, cy: i32, radius: f32, rgba: [u8; 4], erase: bool) {
        let r = radius.max(1.0);
        let ri = r.ceil() as i32;
        let r2 = r * r;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                if (dx * dx + dy * dy) as f32 <= r2 {
                    self.blend_px(cx + dx, cy + dy, rgba, erase);
                }
            }
        }
        self.dirty = true;
    }

    fn draw_line(&mut self, a: [i32; 2], b: [i32; 2], radius: f32, rgba: [u8; 4], erase: bool) {
        if a == b {
            return;
        }
        let dx = (b[0] - a[0]) as f32;
        let dy = (b[1] - a[1]) as f32;
        let steps = dx.abs().max(dy.abs()).max(1.0) as i32;
        let step_stride = (radius * 0.25).max(1.0) as i32;
        let mut i = step_stride;
        while i < steps {
            let t = i as f32 / steps as f32;
            let x = (a[0] as f32 + dx * t).round() as i32;
            let y = (a[1] as f32 + dy * t).round() as i32;
            self.stamp_circle(x, y, radius, rgba, erase);
            i += step_stride;
        }
        self.stamp_circle(b[0], b[1], radius, rgba, erase);
    }

    /// Line tool: includes both end points.
    fn draw_line_full(&mut self, a: [i32; 2], b: [i32; 2], radius: f32, rgba: [u8; 4]) {
        self.stamp_circle(a[0], a[1], radius, rgba, false);
        self.draw_line(a, b, radius, rgba, false);
    }

    fn draw_rect(&mut self, a: [i32; 2], b: [i32; 2], rgba: [u8; 4]) {
        let x0 = a[0].min(b[0]).max(0);
        let x1 = a[0].max(b[0]).min(self.width as i32 - 1);
        let y0 = a[1].min(b[1]).max(0);
        let y1 = a[1].max(b[1]).min(self.height as i32 - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.blend_px(x, y, rgba, false);
            }
        }
        self.dirty = true;
    }

    fn draw_ellipse(&mut self, a: [i32; 2], b: [i32; 2], rgba: [u8; 4]) {
        let cx = (a[0] + b[0]) as f32 * 0.5;
        let cy = (a[1] + b[1]) as f32 * 0.5;
        let rx = ((a[0] - b[0]).abs() as f32 * 0.5).max(1.0);
        let ry = ((a[1] - b[1]).abs() as f32 * 0.5).max(1.0);
        let x0 = (a[0].min(b[0])).max(0);
        let x1 = (a[0].max(b[0])).min(self.width as i32 - 1);
        let y0 = (a[1].min(b[1])).max(0);
        let y1 = (a[1].max(b[1])).min(self.height as i32 - 1);
        for y in y0..=y1 {
            let ny = (y as f32 - cy) / ry;
            for x in x0..=x1 {
                let nx = (x as f32 - cx) / rx;
                if nx * nx + ny * ny <= 1.0 {
                    self.blend_px(x, y, rgba, false);
                }
            }
        }
        self.dirty = true;
    }

    fn flood_fill(&mut self, sx: i32, sy: i32, rgba: [u8; 4]) {
        if sx < 0 || sy < 0 || sx >= self.width as i32 || sy >= self.height as i32 {
            return;
        }
        let w = self.width as usize;
        let h = self.height as usize;
        let start_idx = (sy as usize * w + sx as usize) * 4;
        let target = [
            self.pixels[start_idx],
            self.pixels[start_idx + 1],
            self.pixels[start_idx + 2],
            self.pixels[start_idx + 3],
        ];
        if target == rgba {
            return;
        }
        self.push_undo();
        // Mark pixels as filled when they are queued so nothing is pushed twice.
        self.pixels[start_idx..start_idx + 4].copy_from_slice(&rgba);
        let mut stack = vec![(sx as usize, sy as usize)];
        let try_push = |nx: usize, ny: usize, px: &mut Vec<u8>, st: &mut Vec<(usize, usize)>| {
            let i = (ny * w + nx) * 4;
            if px[i..i + 4] == target {
                px[i..i + 4].copy_from_slice(&rgba);
                st.push((nx, ny));
            }
        };
        while let Some((x, y)) = stack.pop() {
            if x > 0 {
                try_push(x - 1, y, &mut self.pixels, &mut stack);
            }
            if x + 1 < w {
                try_push(x + 1, y, &mut self.pixels, &mut stack);
            }
            if y > 0 {
                try_push(x, y - 1, &mut self.pixels, &mut stack);
            }
            if y + 1 < h {
                try_push(x, y + 1, &mut self.pixels, &mut stack);
            }
        }
        self.dirty = true;
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) -> &TextureHandle {
        if self.dirty || self.texture.is_none() {
            let img = ColorImage::from_rgba_unmultiplied(
                [self.width as usize, self.height as usize],
                &self.pixels,
            );
            self.texture = Some(ctx.load_texture("draw_canvas_tex", img, TextureOptions::NEAREST));
            self.dirty = false;
        }
        self.texture.get_or_insert_with(|| {
            let img = ColorImage::from_rgba_unmultiplied(
                [self.width as usize, self.height as usize],
                &self.pixels,
            );
            ctx.load_texture("draw_canvas_tex", img, TextureOptions::NEAREST)
        })
    }
}

pub enum DrawAction {
    Call { method: &'static str, args: Value },
    Log(String),
}

pub fn draw(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut DrawState,
    ctx: &egui::Context,
    actions: &mut Vec<DrawAction>,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height().max(220.0);

    match widgets::compute_split_layout(total_w, total_h, 260.0, 180.0) {
        widgets::SplitLayout::SideBySide { left_w, right_w } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SPLIT_GAP;
                draw_controls(ui, theme, state, ctx, left_w, total_h, actions);
                draw_canvas(ui, theme, state, ctx, right_w, total_h);
            });
        }
        widgets::SplitLayout::Stacked {
            width,
            preview_h,
            controls_h,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPLIT_GAP;
                draw_canvas(ui, theme, state, ctx, width, preview_h);
                draw_controls(ui, theme, state, ctx, width, controls_h, actions);
            });
        }
    }
}

fn draw_controls(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut DrawState,
    ctx: &egui::Context,
    left_w: f32,
    total_h: f32,
    actions: &mut Vec<DrawAction>,
) {
    let card_outer_w = (left_w - 10.0).max(120.0);

    // Left tool sidebar
    ui.allocate_ui_with_layout(
        egui::vec2(left_w, total_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
                ui.set_max_width(left_w);
                egui::ScrollArea::vertical()
                    .id_salt("draw_left")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header(ui, theme, "Tools", |_| {});
                            ui.add_space(6.0);
                            let tools = [
                                (DrawTool::Brush, "Brush"),
                                (DrawTool::Eraser, "Eraser"),
                                (DrawTool::Line, "Line"),
                                (DrawTool::Rect, "Rect"),
                                (DrawTool::Ellipse, "Ellipse"),
                                (DrawTool::Fill, "Fill"),
                            ];
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                                for (t, lbl) in tools {
                                    let sel = state.tool == t;
                                    if widgets::toggle_pill_button(ui, theme, lbl, sel).clicked() {
                                        state.tool = t;
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Size").small().color(theme.text_secondary));
                                ui.add(egui::Slider::new(&mut state.brush_size, 1.0..=80.0).suffix("px"));
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Color").small().color(theme.text_secondary));
                                ui.color_edit_button_srgba_unmultiplied(&mut state.color);
                            });
                            ui.add_space(4.0);
                            let swatches: &[[u8; 4]] = &[
                                [255, 255, 255, 255],
                                [0, 0, 0, 255],
                                [255, 69, 58, 255],
                                [255, 214, 10, 255],
                                [48, 209, 88, 255],
                                [10, 132, 255, 255],
                                [191, 90, 242, 255],
                                [255, 159, 10, 255],
                            ];
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                for sw in swatches {
                                    let col = Color32::from_rgba_unmultiplied(sw[0], sw[1], sw[2], sw[3]);
                                    if widgets::swatch_circle(
                                        ui,
                                        theme,
                                        20.0,
                                        Some(col),
                                        false,
                                        state.color == *sw,
                                        "",
                                    )
                                    .clicked()
                                    {
                                        state.color = *sw;
                                    }
                                }
                            });
                        });

                        ui.add_space(SHELL_GAP);

                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header(ui, theme, "History & Canvas", |_| {});
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if widgets::small_button(ui, theme, "Undo", !state.undo_stack.is_empty()).clicked() {
                                    state.undo();
                                }
                                if widgets::small_button(ui, theme, "Redo", !state.redo_stack.is_empty()).clicked() {
                                    state.redo();
                                }
                                if widgets::small_button(ui, theme, "Clear", true).clicked() {
                                    state.clear();
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                widgets::styled_text_edit(ui, theme, &mut state.resize_w, "1024", true, 62.0);
                                ui.label("×");
                                widgets::styled_text_edit(ui, theme, &mut state.resize_h, "1024", true, 62.0);
                                if widgets::small_button(ui, theme, "Resize", true).clicked() {
                                    let nw = state.resize_w.trim().parse().unwrap_or(1024);
                                    let nh = state.resize_h.trim().parse().unwrap_or(1024);
                                    state.resize_canvas(nw, nh);
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if widgets::small_button(ui, theme, "Load Ref", true).clicked() {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .add_filter("Images", &["png", "jpg", "jpeg", "bmp"])
                                        .pick_file()
                                    {
                                        if let Some((tex, _)) = image_util::load_texture_from_path(ctx, "draw_ref_tex", &p, 1200) {
                                            state.ref_texture = Some(tex);
                                        }
                                    }
                                }
                                if state.ref_texture.is_some()
                                    && widgets::small_button(ui, theme, "Clear Ref", true).clicked()
                                {
                                    state.ref_texture = None;
                                }
                            });
                            if state.ref_texture.is_some() {
                                ui.add(egui::Slider::new(&mut state.ref_opacity, 0.05..=1.0).text("Ref α"));
                            }
                        });

                        ui.add_space(SHELL_GAP);

                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header(ui, theme, "Export PNG", |_| {});
                            ui.add_space(4.0);
                            widgets::styled_text_edit(
                                ui,
                                theme,
                                &mut state.filename,
                                "drawing.png (optional)",
                                false,
                                f32::INFINITY,
                            );
                            widgets::wrapped_checkbox(
                                ui,
                                theme,
                                &mut state.add_to_generate,
                                "Add to Generate queue",
                            );
                            ui.add_space(6.0);
                            if widgets::primary_button(ui, theme, "Save PNG", true).clicked() {
                                match image_util::encode_rgba_png_data_url(
                                    state.width,
                                    state.height,
                                    &state.pixels,
                                ) {
                                    Ok(data_url) => {
                                        actions.push(DrawAction::Call {
                                            method: "save_drawing_png",
                                            args: json!([
                                                data_url,
                                                state.filename.trim(),
                                                state.add_to_generate,
                                                false
                                            ]),
                                        });
                                    }
                                    Err(err) => actions.push(DrawAction::Log(err)),
                                }
                            }
                        });
                    });
            },
        );
}

fn draw_canvas(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut DrawState,
    ctx: &egui::Context,
    right_w: f32,
    total_h: f32,
) {
    // Right column: strictly bounded Interactive raster canvas
    widgets::bounded_right_card(ui, theme, Vec2::new(right_w, total_h), |ui, inner_rect| {
            widgets::card_header(ui, theme, &format!("Draw Canvas ({}×{})", state.width, state.height), |_| {});
            ui.add_space(6.0);
            let avail_h = (inner_rect.bottom() - ui.cursor().top()).max(120.0);
            let avail = Vec2::new(inner_rect.width(), avail_h);
            let (outer_rect, _) = ui.allocate_exact_size(avail, Sense::hover());
            let stage_cr = egui::CornerRadius::same(12);
            ui.painter().rect_filled(outer_rect, stage_cr, theme.stage_bg);
            ui.painter().rect_stroke(outer_rect, stage_cr, theme.border_stroke(), egui::StrokeKind::Inside);

            let scale = ((avail.x - 16.0) / state.width as f32)
                .min((avail.y - 16.0) / state.height as f32)
                .clamp(0.05, 1.0);
            let draw_size = Vec2::new(state.width as f32 * scale, state.height as f32 * scale);
            let canvas_rect = Rect::from_center_size(outer_rect.center(), draw_size);
            let resp = ui.interact(canvas_rect, ui.id().with("draw_stage"), Sense::click_and_drag());
            let painter = ui.painter().with_clip_rect(canvas_rect);
                image_util::draw_checkerboard(&painter, canvas_rect, 12.0);
                if let Some(ref_tex) = &state.ref_texture {
                    let a = (state.ref_opacity.clamp(0.0, 1.0) * 255.0) as u8;
                    let rs = ref_tex.size_vec2();
                    let fit = (canvas_rect.width() / rs.x.max(1.0))
                        .min(canvas_rect.height() / rs.y.max(1.0));
                    let ref_rect = Rect::from_center_size(canvas_rect.center(), rs * fit);
                    painter.image(
                        ref_tex.id(),
                        ref_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(255, 255, 255, a),
                    );
                }

                let tex_id = state.ensure_texture(ctx).id();
                painter.image(
                    tex_id,
                    canvas_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                let (cw, ch) = (state.width as f32, state.height as f32);
                let (max_x, max_y) = (state.width as i32 - 1, state.height as i32 - 1);
                let to_px = |p: Pos2| -> [i32; 2] {
                    [
                        ((((p.x - canvas_rect.left()) / canvas_rect.width().max(1.0)) * cw).floor()
                            as i32)
                            .clamp(0, max_x),
                        ((((p.y - canvas_rect.top()) / canvas_rect.height().max(1.0)) * ch).floor()
                            as i32)
                            .clamp(0, max_y),
                    ]
                };

                if resp.drag_started() {
                    let origin = ctx
                        .input(|i| i.pointer.press_origin())
                        .or_else(|| resp.interact_pointer_pos());
                    if let Some(pos) = origin {
                        let px = to_px(pos);
                        match state.tool {
                            DrawTool::Brush | DrawTool::Eraser => {
                                state.push_undo();
                                let erase = state.tool == DrawTool::Eraser;
                                state.stamp_circle(px[0], px[1], state.brush_size * 0.5, state.color, erase);
                                state.last_pt = Some(px);
                            }
                            DrawTool::Fill => {
                                state.flood_fill(px[0], px[1], state.color);
                            }
                            DrawTool::Line | DrawTool::Rect | DrawTool::Ellipse => {
                                state.drag_start = Some(px);
                                state.drag_curr = Some(px);
                            }
                        }
                    }
                } else if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let px = to_px(pos);
                        match state.tool {
                            DrawTool::Brush | DrawTool::Eraser => {
                                state.push_undo();
                                let erase = state.tool == DrawTool::Eraser;
                                state.stamp_circle(px[0], px[1], state.brush_size * 0.5, state.color, erase);
                            }
                            DrawTool::Fill => state.flood_fill(px[0], px[1], state.color),
                            _ => {}
                        }
                    }
                }

                if resp.dragged() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let px = to_px(pos);
                        match state.tool {
                            DrawTool::Brush | DrawTool::Eraser => {
                                let erase = state.tool == DrawTool::Eraser;
                                let from = state.last_pt.unwrap_or(px);
                                state.draw_line(from, px, state.brush_size * 0.5, state.color, erase);
                                state.last_pt = Some(px);
                            }
                            DrawTool::Line | DrawTool::Rect | DrawTool::Ellipse => {
                                state.drag_curr = Some(px);
                            }
                            DrawTool::Fill => {}
                        }
                    }
                }

                if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (state.drag_start.take(), state.drag_curr.take()) {
                        match state.tool {
                            DrawTool::Line => {
                                state.push_undo();
                                state.draw_line_full(a, b, state.brush_size * 0.5, state.color)
                            }
                            DrawTool::Rect => {
                                state.push_undo();
                                state.draw_rect(a, b, state.color)
                            }
                            DrawTool::Ellipse => {
                                state.push_undo();
                                state.draw_ellipse(a, b, state.color)
                            }
                            _ => {}
                        }
                    }
                    state.last_pt = None;
                }

                // Live shape preview while dragging
                if let (Some(a), Some(b)) = (state.drag_start, state.drag_curr) {
                    let to_scr = |pt: [i32; 2]| -> Pos2 {
                        Pos2::new(
                            canvas_rect.left() + pt[0] as f32 / state.width as f32 * canvas_rect.width(),
                            canvas_rect.top() + pt[1] as f32 / state.height as f32 * canvas_rect.height(),
                        )
                    };
                    let pa = to_scr(a);
                    let pb = to_scr(b);
                    let preview_col = Color32::from_rgba_unmultiplied(state.color[0], state.color[1], state.color[2], 180);
                    let preview_fill = Color32::from_rgba_unmultiplied(
                        state.color[0],
                        state.color[1],
                        state.color[2],
                        (state.color[3] as f32 * 0.45).round() as u8,
                    );
                    match state.tool {
                        DrawTool::Line => {
                            painter.line_segment([pa, pb], Stroke::new((state.brush_size * scale).max(1.0), preview_col));
                        }
                        DrawTool::Rect => {
                            let r = Rect::from_two_pos(pa, pb);
                            painter.rect_filled(r, 0.0, preview_fill);
                            painter.rect_stroke(r, 0.0, Stroke::new(2.0_f32, preview_col), egui::StrokeKind::Inside);
                        }
                        DrawTool::Ellipse => {
                            let r = Rect::from_two_pos(pa, pb);
                            painter.add(egui::Shape::ellipse_filled(r.center(), r.size() * 0.5, preview_fill));
                            painter.add(egui::Shape::ellipse_stroke(r.center(), r.size() * 0.5, Stroke::new(2.0_f32, preview_col)));
                        }
                        _ => {}
                    }
                }
        });
}
