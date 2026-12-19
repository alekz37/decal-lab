use crate::image_util;
use crate::json_renderer::{self, ParsedVinylJson};
use crate::theme::{semibold_font, Theme};
use crate::widgets;
use egui::epaint::Mesh;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2,
};
use serde_json::Value;
use std::sync::Arc;

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SurfaceBg {
    Studio,
    Checker,
    Color(Color32),
}

pub enum IgpAction {
    None,
    CropJson(String),
    CropImage(String),
    OpenFile {
        kind: &'static str,
        path: String,
    },
    RerenderLayers {
        vinyl: Arc<ParsedVinylJson>,
        max_layers: usize,
        max_dim: u32,
    },
    SwitchSource {
        kind: &'static str,
        path: String,
    },
}

pub struct InGamePreviewModal {
    pub open: bool,
    pub fullscreen_in_window: bool,
    pub hud_hidden: bool,
    pub title: String,
    pub source_path: String,
    pub is_json: bool,
    pub linked_source_path: Option<String>,
    pub linked_json_path: Option<String>,
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub vinyl: Option<Arc<ParsedVinylJson>>,
    pub total_layers: usize,
    pub visible_layers: usize,
    pub rendered_layers: usize,
    pub rendering: bool,
    pub raster_texture: Option<TextureHandle>,
    pub mode_is_raster: bool,
    zoom: f32, // relative to fit scale (1.0 = fit to viewport)
    pan: Vec2,
    show_grid: bool,
    show_gloss: bool,
    bg: SurfaceBg,
    custom_bg_rgb: [u8; 3],
    slider_dirty: bool,
}

impl Default for InGamePreviewModal {
    fn default() -> Self {
        Self {
            open: false,
            fullscreen_in_window: true,
            hud_hidden: false,
            title: String::new(),
            source_path: String::new(),
            is_json: false,
            linked_source_path: None,
            linked_json_path: None,
            canvas_w: 1024.0,
            canvas_h: 1024.0,
            vinyl: None,
            total_layers: 0,
            visible_layers: 0,
            rendered_layers: 0,
            rendering: false,
            raster_texture: None,
            mode_is_raster: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            show_grid: true,
            show_gloss: true,
            bg: SurfaceBg::Studio,
            custom_bg_rgb: [0x24, 0x63, 0xeb],
            slider_dirty: false,
        }
    }
}

impl InGamePreviewModal {
    pub fn load_from_payload(
        &mut self,
        title: String,
        val: &Value,
        ctx: &egui::Context,
        preserve_links: bool,
    ) -> Option<IgpAction> {
        self.open = true;
        self.fullscreen_in_window = true;
        self.title = title;
        self.source_path = val
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.is_json = val.get("kind").and_then(Value::as_str) == Some("json")
            || self.source_path.to_ascii_lowercase().ends_with(".json");

        if !preserve_links {
            if self.is_json {
                self.linked_json_path = Some(self.source_path.clone());
                self.linked_source_path = None;
            } else {
                self.linked_source_path = Some(self.source_path.clone());
                self.linked_json_path = val
                    .get("linked_json")
                    .and_then(Value::as_str)
                    .map(str::to_string);
            }
        }

        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.vinyl = None;
        self.total_layers = 0;
        self.visible_layers = 0;
        self.rendered_layers = 0;
        self.rendering = false;
        self.raster_texture = None;
        self.slider_dirty = false;

        let mode = val.get("mode").and_then(Value::as_str).unwrap_or("");
        self.canvas_w = val
            .get("width")
            .and_then(Value::as_f64)
            .unwrap_or(1024.0)
            .max(1.0) as f32;
        self.canvas_h = val
            .get("height")
            .and_then(Value::as_f64)
            .unwrap_or(1024.0)
            .max(1.0) as f32;

        if mode == "raster" || (val.get("data_url").is_some() && mode != "vector") {
            self.mode_is_raster = true;
            if let Some(url) = val.get("data_url").and_then(Value::as_str) {
                if let Some(bytes) = image_util::decode_data_url(url) {
                    if let Some((tex, orig)) =
                        image_util::load_texture_from_bytes(ctx, "igp_raster_tex", &bytes, 2048)
                    {
                        if val.get("width").and_then(Value::as_f64).unwrap_or(0.0) <= 0.0 {
                            self.canvas_w = orig[0].max(1) as f32;
                            self.canvas_h = orig[1].max(1) as f32;
                        }
                        self.raster_texture = Some(tex);
                    }
                }
            }
            return None;
        }

        self.mode_is_raster = false;
        if let Some(parsed) = json_renderer::parse_vinyl_from_compact_payload(val) {
            self.canvas_w = parsed.width.max(1) as f32;
            self.canvas_h = parsed.height.max(1) as f32;
            let count = parsed.shapes.len();
            let arc = Arc::new(parsed);
            self.vinyl = Some(Arc::clone(&arc));
            self.total_layers = count;
            self.visible_layers = count;
            self.rendered_layers = count;
            self.rendering = true;
            return Some(IgpAction::RerenderLayers {
                vinyl: arc,
                max_layers: count,
                max_dim: 2048,
            });
        }
        None
    }
}

fn draw_studio_background(painter: &egui::Painter, rect: Rect) {
    let center = Pos2::new(rect.center().x, rect.top() + rect.height() * 0.35);
    let rx = rect.width().max(1.0) * 0.72;
    let ry = rect.height().max(1.0) * 0.72;
    let segs = 28usize;
    let inner = Color32::from_rgb(0x27, 0x2c, 0x38);
    let outer = Color32::from_rgb(0x0f, 0x11, 0x16);
    painter.rect_filled(rect, 8.0, outer);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, inner);
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        mesh.colored_vertex(
            Pos2::new(center.x + a.cos() * rx, center.y + a.sin() * ry),
            outer,
        );
    }
    for i in 1..=segs as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Smooth, realistic automotive clearcoat reflection painted strictly over the vinyl `bounds`
/// using an 18×12 additive gaussian vertex grid (zero hard edges, zero triangles, zero milky wash).
fn draw_car_gloss_overlay(painter: &egui::Painter, bounds: Rect) {
    if bounds.width() < 8.0 || bounds.height() < 8.0 {
        return;
    }
    const COLS: usize = 18;
    const ROWS: usize = 12;
    let mut mesh = Mesh::default();
    for iy in 0..=ROWS {
        let v = iy as f32 / ROWS as f32;
        let y = bounds.top() + v * bounds.height();
        for ix in 0..=COLS {
            let u = ix as f32 / COLS as f32;
            let x = bounds.left() + u * bounds.width();

            // Soft overhead studio softbox (centered near top edge)
            let dx = (u - 0.5) / 0.48;
            let dy = (v + 0.08) / 0.42;
            let softbox = (-(dx * dx + dy * dy) * 1.15).exp() * 0.65;

            // Subtle diagonal clearcoat highlight band
            let diag_d = (u * 0.72 + v * 0.92 - 0.44) / 0.19;
            let band = (-(diag_d * diag_d) * 1.3).exp() * 0.38;

            // Gentle edge fade so reflection hugs the surface naturally
            let ex = (u * 6.0).min(1.0) * ((1.0 - u) * 6.0).min(1.0);
            let ey = (v * 6.0).min(1.0) * ((1.0 - v) * 6.0).min(1.0);
            let edge = ex * ey;

            let intensity = ((softbox + band) * edge).clamp(0.0, 1.0);
            let r = (intensity * 15.0).round() as u8;
            let g = (intensity * 16.0).round() as u8;
            let b = (intensity * 19.0).round() as u8;
            // Pure additive blend (alpha = 0): zero milky grey veil on OLED blacks
            mesh.colored_vertex(Pos2::new(x, y), Color32::from_rgba_premultiplied(r, g, b, 0));
        }
    }
    let stride = COLS + 1;
    for iy in 0..ROWS {
        for ix in 0..COLS {
            let a = (iy * stride + ix) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            mesh.add_triangle(a, b, d);
            mesh.add_triangle(a, d, c);
        }
    }
    painter.with_clip_rect(bounds).add(egui::Shape::mesh(mesh));
}

fn draw_adaptive_fh6_grid(
    painter: &egui::Painter,
    bounds: Rect,
    canvas_w: f32,
    canvas_h: f32,
    scale: f32,
) {
    let grid_painter = painter.with_clip_rect(bounds);
    let mut step = 50.0_f32;
    while step * scale < 18.0 && step < 4096.0 {
        step *= 2.0;
    }
    while step * scale > 140.0 && step > 10.0 {
        step *= 0.5;
    }

    let minor_col = Color32::from_rgba_premultiplied(36, 40, 48, 56);
    let mut x = step;
    while x < canvas_w {
        let sx = bounds.left() + x * scale;
        grid_painter.line_segment(
            [Pos2::new(sx, bounds.top()), Pos2::new(sx, bounds.bottom())],
            Stroke::new(1.0_f32, minor_col),
        );
        x += step;
    }
    let mut y = step;
    while y < canvas_h {
        let sy = bounds.top() + y * scale;
        grid_painter.line_segment(
            [Pos2::new(bounds.left(), sy), Pos2::new(bounds.right(), sy)],
            Stroke::new(1.0_f32, minor_col),
        );
        y += step;
    }

    // FH6 Editor center crosshairs
    let cx = bounds.center().x;
    let cy = bounds.center().y;
    let cross_col = Color32::from_rgba_premultiplied(66, 165, 255, 118);
    grid_painter.line_segment(
        [Pos2::new(cx, bounds.top()), Pos2::new(cx, bounds.bottom())],
        Stroke::new(1.0_f32, cross_col),
    );
    grid_painter.line_segment(
        [Pos2::new(bounds.left(), cy), Pos2::new(bounds.right(), cy)],
        Stroke::new(1.0_f32, cross_col),
    );

    // Crisp 1px vinyl boundary border
    painter.rect_stroke(
        bounds,
        0.0,
        Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(110, 116, 130, 130)),
        StrokeKind::Inside,
    );
}

fn zoom_at_center(state: &mut InGamePreviewModal, base_scale: f32, new_actual_scale: f32) {
    let base = base_scale.max(1e-4);
    let old_zoom = state.zoom.max(1e-4);
    let min_scale = base * MIN_ZOOM;
    let max_scale = (base * MAX_ZOOM).max(MAX_ZOOM);
    let clamped = new_actual_scale.clamp(min_scale.min(0.1), max_scale);
    let new_zoom = (clamped / base).clamp(MIN_ZOOM, MAX_ZOOM * 4.0);
    state.pan *= new_zoom / old_zoom;
    state.zoom = new_zoom;
}

pub fn draw(ctx: &egui::Context, theme: &Theme, state: &mut InGamePreviewModal) -> IgpAction {
    if !state.open {
        return IgpAction::None;
    }
    let mut action = IgpAction::None;
    let mut close = false;

    // Keyboard shortcuts matching old HTML `ingame_preview.js`
    let (esc, k_f, k_h, k_g, k_plus, k_minus, k_0, k_1) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::F),
            i.key_pressed(egui::Key::H),
            i.key_pressed(egui::Key::G),
            i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals),
            i.key_pressed(egui::Key::Minus),
            i.key_pressed(egui::Key::Num0),
            i.key_pressed(egui::Key::Num1),
        )
    });
    if esc {
        if state.fullscreen_in_window {
            state.fullscreen_in_window = false;
        } else {
            close = true;
        }
    }
    if k_f {
        state.fullscreen_in_window = !state.fullscreen_in_window;
    }
    if k_h {
        state.hud_hidden = !state.hud_hidden;
    }
    if k_g {
        state.show_grid = !state.show_grid;
    }

    let screen = ctx.screen_rect();
    let is_fullscreen = state.fullscreen_in_window;
    let mut draw_body = |ui: &mut Ui| {
            // Compute a stable base_scale estimate for zoom controls in toolbar
            let avail_w = ui.available_width().max(120.0);
            let header_h = 34.0;
            let toolbar_h = if state.hud_hidden { 0.0 } else { 42.0 };
            let layer_h = if !state.hud_hidden && !state.mode_is_raster && state.total_layers > 0 {
                44.0
            } else {
                0.0
            };
            let est_stage_h = (ui.available_height() - header_h - toolbar_h - layer_h - 16.0).max(160.0);
            let est_base_scale = (avail_w / state.canvas_w.max(1.0))
                .min(est_stage_h / state.canvas_h.max(1.0))
                * 0.92;

            // Header bar (full parity with HTML)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("In-Game Preview")
                        .font(semibold_font(15.0))
                        .color(theme.text_primary),
                );
                if !state.title.is_empty() {
                    let fname_max_w = (avail_w - 640.0).clamp(90.0, 240.0);
                    widgets::truncated_badge_pill(
                        ui,
                        theme,
                        &state.title,
                        fname_max_w,
                        theme.text_muted,
                    );
                }
                let meta_txt = if state.mode_is_raster {
                    format!("{:.0}×{:.0}", state.canvas_w, state.canvas_h)
                } else if state.total_layers > 0 {
                    format!(
                        "{:.0}×{:.0} • {} layers",
                        state.canvas_w, state.canvas_h, state.total_layers
                    )
                } else {
                    format!("{:.0}×{:.0}", state.canvas_w, state.canvas_h)
                };
                widgets::badge_pill(ui, theme, &meta_txt, theme.text_muted);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::close_icon_button(ui, theme, 28.0).clicked() {
                        close = true;
                    }
                    if widgets::expand_icon_button(
                        ui,
                        theme,
                        state.fullscreen_in_window,
                        "Fullscreen (F)",
                    )
                    .clicked()
                    {
                        state.fullscreen_in_window = !state.fullscreen_in_window;
                    }
                    if widgets::toggle_pill_button(ui, theme, "HUD", !state.hud_hidden)
                        .on_hover_text("Toggle HUD (H)")
                        .clicked()
                    {
                        state.hud_hidden = !state.hud_hidden;
                    }
                    if widgets::small_button(ui, theme, "Open JSON / Image", true).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Vinyl JSON & Images", &["json", "png", "jpg", "jpeg", "bmp"])
                            .add_filter("Geometry JSON", &["json"])
                            .add_filter("Images", &["png", "jpg", "jpeg", "bmp"])
                            .pick_file()
                        {
                            let is_j = p
                                .extension()
                                .and_then(|s| s.to_str())
                                .map(|s| s.eq_ignore_ascii_case("json"))
                                .unwrap_or(false);
                            action = IgpAction::OpenFile {
                                kind: if is_j { "json" } else { "image" },
                                path: p.to_string_lossy().to_string(),
                            };
                        }
                    }
                    if !state.source_path.is_empty()
                        && widgets::small_button(ui, theme, "Crop", true).clicked()
                    {
                        action = if state.is_json {
                            IgpAction::CropJson(state.source_path.clone())
                        } else {
                            IgpAction::CropImage(state.source_path.clone())
                        };
                        close = true;
                    }
                    if state.linked_source_path.is_some() && state.linked_json_path.is_some() {
                        let lbl = if state.is_json {
                            "View Source Image"
                        } else {
                            "View Vinyl JSON"
                        };
                        if widgets::small_button(ui, theme, lbl, true).clicked() {
                            if state.is_json {
                                if let Some(sp) = state.linked_source_path.clone() {
                                    action = IgpAction::SwitchSource {
                                        kind: "image",
                                        path: sp,
                                    };
                                }
                            } else if let Some(jp) = state.linked_json_path.clone() {
                                action = IgpAction::SwitchSource {
                                    kind: "json",
                                    path: jp,
                                };
                            }
                        }
                    }
                });
            });

            // Toolbar (hidden when HUD toggle is off)
            if !state.hud_hidden {
                ui.add_space(6.0);
                widgets::recessed_frame(theme).show(ui, |ui| {
                    let row_w = ui.available_width();
                    let (row_rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 26.0), Sense::hover());

                    // Left: circular swatches + rainbow picker
                    ui.allocate_new_ui(
                        egui::UiBuilder::new()
                            .max_rect(row_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let d = 21.0;
                            let swatches: &[(&str, SurfaceBg, Option<Color32>, bool)] = &[
                                (
                                    "FH6 Studio",
                                    SurfaceBg::Studio,
                                    Some(Color32::from_rgb(0x1c, 0x1f, 0x26)),
                                    false,
                                ),
                                ("Checkerboard", SurfaceBg::Checker, None, true),
                                (
                                    "Pearl White",
                                    SurfaceBg::Color(Color32::from_rgb(0xee, 0xf1, 0xf5)),
                                    Some(Color32::from_rgb(0xee, 0xf1, 0xf5)),
                                    false,
                                ),
                                (
                                    "Obsidian Black",
                                    SurfaceBg::Color(Color32::from_rgb(0x0d, 0x0f, 0x13)),
                                    Some(Color32::from_rgb(0x0d, 0x0f, 0x13)),
                                    false,
                                ),
                                (
                                    "Forza Red",
                                    SurfaceBg::Color(Color32::from_rgb(0xc9, 0x1c, 0x24)),
                                    Some(Color32::from_rgb(0xc9, 0x1c, 0x24)),
                                    false,
                                ),
                                (
                                    "Horizon Blue",
                                    SurfaceBg::Color(Color32::from_rgb(0x14, 0x57, 0xb8)),
                                    Some(Color32::from_rgb(0x14, 0x57, 0xb8)),
                                    false,
                                ),
                                (
                                    "Metallic Silver",
                                    SurfaceBg::Color(Color32::from_rgb(0x8c, 0x95, 0xa3)),
                                    Some(Color32::from_rgb(0x8c, 0x95, 0xa3)),
                                    false,
                                ),
                            ];
                            for (label, mode, col, is_checker) in swatches {
                                if widgets::swatch_circle(
                                    ui,
                                    theme,
                                    d,
                                    *col,
                                    *is_checker,
                                    state.bg == *mode,
                                    label,
                                )
                                .clicked()
                                {
                                    state.bg = *mode;
                                }
                            }
                            let custom_col = Color32::from_rgb(
                                state.custom_bg_rgb[0],
                                state.custom_bg_rgb[1],
                                state.custom_bg_rgb[2],
                            );
                            let custom_active = state.bg == SurfaceBg::Color(custom_col)
                                && !swatches.iter().any(|(_, m, _, _)| *m == state.bg);
                            if widgets::rainbow_color_picker_circle(
                                ui,
                                theme,
                                "igp_custom_bg_picker",
                                &mut state.custom_bg_rgb,
                                custom_active,
                                d,
                                "Custom Car Paint",
                            ) {
                                state.bg = SurfaceBg::Color(Color32::from_rgb(
                                    state.custom_bg_rgb[0],
                                    state.custom_bg_rgb[1],
                                    state.custom_bg_rgb[2],
                                ));
                            }
                        },
                    );

                    // Center: FH6 Grid & Car Gloss toggle pills (clamped safely between swatches and zoom)
                    let left_reserve = 224.0;
                    let right_reserve = 178.0;
                    let center_w = 158.0_f32;
                    let min_cx = row_rect.left() + left_reserve;
                    let max_cx = (row_rect.right() - right_reserve - center_w).max(min_cx);
                    let ideal_cx = row_rect.center().x - center_w * 0.5;
                    let center_rect = Rect::from_min_size(
                        Pos2::new(ideal_cx.clamp(min_cx, max_cx), row_rect.top()),
                        Vec2::new(center_w, row_rect.height()),
                    );
                    ui.allocate_new_ui(
                        egui::UiBuilder::new()
                            .max_rect(center_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if widgets::toggle_pill_button(ui, theme, "FH6 Grid", state.show_grid)
                                .on_hover_text("Toggle FH6 Grid (G)")
                                .clicked()
                            {
                                state.show_grid = !state.show_grid;
                            }
                            if widgets::toggle_pill_button(ui, theme, "Car Gloss", state.show_gloss)
                                .on_hover_text("Toggle Car Gloss overlay")
                                .clicked()
                            {
                                state.show_gloss = !state.show_gloss;
                            }
                        },
                    );

                    // Right: Zoom controls (−, 49%, +, Fit)
                    ui.allocate_new_ui(
                        egui::UiBuilder::new()
                            .max_rect(row_rect)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if widgets::small_button(ui, theme, "Fit", true)
                                .on_hover_text("Fit to view (0)")
                                .clicked()
                            {
                                state.zoom = 1.0;
                                state.pan = Vec2::ZERO;
                            }
                            if widgets::small_button(ui, theme, "+", true)
                                .on_hover_text("Zoom in (+)")
                                .clicked()
                            {
                                let cur = est_base_scale * state.zoom;
                                zoom_at_center(state, est_base_scale, cur * 1.25);
                            }
                            let pct_lbl = format!("{:.0}%", (est_base_scale * state.zoom * 100.0).max(1.0));
                            if widgets::small_button(ui, theme, &pct_lbl, true)
                                .on_hover_text("Reset to 100% actual size (1)")
                                .clicked()
                            {
                                zoom_at_center(state, est_base_scale, 1.0);
                            }
                            if widgets::small_button(ui, theme, "−", true)
                                .on_hover_text("Zoom out (−)")
                                .clicked()
                            {
                                let cur = est_base_scale * state.zoom;
                                zoom_at_center(state, est_base_scale, cur / 1.25);
                            }
                        },
                    );
                });
            }

            // Keyboard zoom shortcuts stay active even when the HUD is hidden.
            if k_0 {
                state.zoom = 1.0;
                state.pan = Vec2::ZERO;
            } else if k_plus {
                let cur = est_base_scale * state.zoom;
                zoom_at_center(state, est_base_scale, cur * 1.25);
            } else if k_1 {
                zoom_at_center(state, est_base_scale, 1.0);
            } else if k_minus {
                let cur = est_base_scale * state.zoom;
                zoom_at_center(state, est_base_scale, cur / 1.25);
            }

            ui.add_space(6.0);

            let layer_bar_reserve =
                if !state.hud_hidden && !state.mode_is_raster && state.total_layers > 0 {
                    50.0
                } else {
                    4.0
                };

            let stage_h = (ui.available_height() - layer_bar_reserve).max(140.0);
            let (stage_rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), stage_h), Sense::click_and_drag());

            let base_scale = (stage_rect.width().max(40.0) / state.canvas_w.max(1.0))
                .min(stage_rect.height().max(40.0) / state.canvas_h.max(1.0))
                * 0.92;

            // Cursor-anchored scroll zoom
            if resp.hovered() {
                let scroll = ctx.input(|i| i.raw_scroll_delta.y);
                if scroll != 0.0 {
                    let old_zoom = state.zoom;
                    let factor = (1.0 + scroll * 0.0015).clamp(0.75, 1.35);
                    let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM * 4.0);
                    if let Some(pointer) = resp.hover_pos() {
                        let rel = pointer - (stage_rect.center() + state.pan);
                        let ratio = new_zoom / old_zoom.max(1e-4);
                        state.pan -= rel * (ratio - 1.0);
                    }
                    state.zoom = new_zoom;
                }
            }
            // Double-click to zoom in / reset to Fit
            if resp.double_clicked() {
                if state.zoom < 1.45 {
                    let old_zoom = state.zoom;
                    let new_zoom = (2.5_f32).max(2.0 / base_scale.max(1e-4)).min(6.0);
                    if let Some(pointer) = resp.interact_pointer_pos() {
                        let rel = pointer - (stage_rect.center() + state.pan);
                        let ratio = new_zoom / old_zoom.max(1e-4);
                        state.pan -= rel * (ratio - 1.0);
                    }
                    state.zoom = new_zoom;
                } else {
                    state.zoom = 1.0;
                    state.pan = Vec2::ZERO;
                }
            }
            if resp.dragged() {
                state.pan += resp.drag_delta();
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            } else if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::Grab);
            }

            let stage_cr = CornerRadius::same(12);
            let painter = ui.painter().with_clip_rect(stage_rect);
            match state.bg {
                SurfaceBg::Studio => {
                    draw_studio_background(&painter, stage_rect);
                }
                SurfaceBg::Checker => {
                    image_util::draw_checkerboard(&painter, stage_rect, 14.0);
                }
                SurfaceBg::Color(c) => {
                    painter.rect_filled(stage_rect, stage_cr, c);
                }
            }
            painter.rect_stroke(
                stage_rect,
                stage_cr,
                theme.border_stroke(),
                StrokeKind::Inside,
            );

            let scale = base_scale * state.zoom;
            let origin = stage_rect.center() + state.pan
                - Vec2::new(state.canvas_w * 0.5 * scale, state.canvas_h * 0.5 * scale);
            let bounds = Rect::from_min_size(
                origin,
                Vec2::new(state.canvas_w * scale, state.canvas_h * scale),
            );

            // Subtle drop shadow behind vinyl canvas
            painter.rect_filled(
                bounds.translate(Vec2::new(0.0, 6.0)),
                0.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, 95),
            );

            if let Some(tex) = &state.raster_texture {
                painter.image(
                    tex.id(),
                    bounds,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                let msg = if state.rendering {
                    "Rendering vinyl preview..."
                } else {
                    "Preview image unavailable."
                };
                painter.text(
                    stage_rect.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    egui::FontId::proportional(13.0),
                    theme.text_muted,
                );
            }

            if state.show_grid {
                draw_adaptive_fh6_grid(&painter, bounds, state.canvas_w, state.canvas_h, scale);
            }

            if state.show_gloss {
                draw_car_gloss_overlay(&painter, bounds);
            }

            // Floating bottom-left HUD pill with live cursor coordinates
            if !state.hud_hidden {
                let coord_txt = if let Some(ptr) = resp.hover_pos() {
                    let wx = ((ptr.x - bounds.left()) / scale.max(1e-4)).floor() as i32;
                    let wy = ((ptr.y - bounds.top()) / scale.max(1e-4)).floor() as i32;
                    if wx >= 0
                        && wy >= 0
                        && wx < state.canvas_w as i32
                        && wy < state.canvas_h as i32
                    {
                        format!("X: {wx} , Y: {wy}")
                    } else {
                        "X: — , Y: —".to_string()
                    }
                } else {
                    "X: — , Y: —".to_string()
                };
                let hud_text = format!(
                    "{coord_txt}  •  Scroll to zoom • Drag to pan • Double-click to zoom"
                );
                let hud_font = egui::FontId::monospace(11.0);
                let galley = painter.layout_no_wrap(hud_text.clone(), hud_font.clone(), theme.text_secondary);
                let hud_rect = Rect::from_min_size(
                    Pos2::new(stage_rect.left() + 12.0, stage_rect.bottom() - 34.0),
                    Vec2::new(galley.size().x + 22.0, 22.0),
                );
                let cr = CornerRadius::same(255);
                painter.rect_filled(hud_rect, cr, Color32::from_rgba_premultiplied(12, 14, 18, 210));
                painter.rect_stroke(hud_rect, cr, theme.border_stroke(), StrokeKind::Inside);
                painter.text(
                    hud_rect.center(),
                    Align2::CENTER_CENTER,
                    hud_text,
                    hud_font,
                    theme.text_secondary,
                );
            }

            // Full-width bottom Layer Slider bar (hidden if HUD is off or raster mode)
            if !state.hud_hidden && !state.mode_is_raster && state.total_layers > 0 {
                ui.add_space(6.0);
                widgets::recessed_frame(theme).show(ui, |ui| {
                    let row_w = ui.available_width();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Layers")
                                .font(semibold_font(12.2))
                                .color(theme.text_primary),
                        );
                        let max_l = state.total_layers;
                        let readout = format!("{} / {}", state.visible_layers, max_l);
                        let readout_w = ui
                            .painter()
                            .layout_no_wrap(
                                format!("{max_l} / {max_l}"),
                                egui::FontId::monospace(11.5),
                                theme.text_muted,
                            )
                            .size()
                            .x
                            + 16.0;
                        let slider_w = (row_w - 60.0 - readout_w).max(100.0);
                        ui.spacing_mut().slider_width = slider_w;
                        let sl = ui.add(
                            egui::Slider::new(&mut state.visible_layers, 0..=max_l)
                                .show_value(false),
                        );
                        if sl.changed() {
                            state.slider_dirty = true;
                            if matches!(action, IgpAction::None) {
                                if let Some(v) = &state.vinyl {
                                    if state.visible_layers != state.rendered_layers {
                                        state.rendered_layers = state.visible_layers;
                                        state.rendering = true;
                                        action = IgpAction::RerenderLayers {
                                            vinyl: Arc::clone(v),
                                            max_layers: state.visible_layers,
                                            max_dim: 1024,
                                        };
                                    }
                                }
                            }
                        } else if state.slider_dirty && !sl.dragged() {
                            state.slider_dirty = false;
                            if matches!(action, IgpAction::None) {
                                if let Some(v) = &state.vinyl {
                                    state.rendered_layers = state.visible_layers;
                                    state.rendering = true;
                                    action = IgpAction::RerenderLayers {
                                        vinyl: Arc::clone(v),
                                        max_layers: state.visible_layers,
                                        max_dim: 2048,
                                    };
                                }
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(readout)
                                    .monospace()
                                    .size(11.5)
                                    .color(theme.text_muted),
                            );
                        });
                    });
                });
            }
    };

    if is_fullscreen {
        egui::Area::new(egui::Id::new("igp_modal_fs"))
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
                        draw_body(ui);
                    },
                );
            });
    } else {
        egui::Area::new(egui::Id::new("igp_backdrop"))
            .fixed_pos(Pos2::ZERO)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 185));
                ui.allocate_rect(screen, Sense::click());
            });

        let max_outer = screen.shrink(20.0);
        let outer_w = (screen.width() * 0.90)
            .clamp(560.0, 1280.0)
            .min(max_outer.width());
        let outer_h = (screen.height() * 0.88)
            .clamp(420.0, 840.0)
            .min(max_outer.height());
        let inner_size = Vec2::new((outer_w - 36.0).max(240.0), (outer_h - 36.0).max(200.0));

        egui::Window::new("In-Game Preview")
            .id(egui::Id::new("igp_modal_win"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .frame(widgets::modal_frame(theme))
            .fixed_size(inner_size)
            .show(ctx, draw_body);
    }

    if close {
        state.open = false;
        state.raster_texture = None;
        state.vinyl = None;
    }
    action
}
