use crate::image_util;
use crate::json_renderer::ParsedVinylJson;
use crate::theme::{semibold_font, Theme};
use crate::widgets;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2,
};
use std::path::Path;
use std::sync::Arc;

const STANDARD_TEMPLATES: [u32; 6] = [100, 500, 1000, 1500, 2000, 3000];

pub fn recommend_template(total_layers: usize) -> Option<u32> {
    if total_layers > 3000 {
        return None;
    }
    for t in STANDARD_TEMPLATES {
        if t as usize >= total_layers {
            return Some(t);
        }
    }
    Some(3000)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CropKind {
    Image,
    Json,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AspectLock {
    Free,
    Square,
    Wide16x9,
    Ratio4x3,
    Ratio3x2,
}

#[derive(Clone, Debug)]
pub enum CropBanner {
    OkJson {
        output_path: String,
        title: String,
        details: String,
        recommended_template: Option<u32>,
    },
    Error(String),
}

pub struct CropModal {
    pub open: bool,
    pub loading: bool,
    pub applying: bool,
    pub kind: CropKind,
    pub path: String,
    pub filename: String,
    pub orig_w: u32,
    pub orig_h: u32,
    pub texture: Option<TextureHandle>,
    pub vinyl: Option<Arc<ParsedVinylJson>>,
    // Normalized rect (0..1)
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    // Editable numeric inputs synced with crop rect
    x_text: String,
    y_text: String,
    w_text: String,
    h_text: String,
    pub aspect: AspectLock,
    pub json_mode: String,
    pub replace_in_queue: bool,
    pub result_banner: Option<CropBanner>,
    drag_mode: Option<DragHandle>,
    drag_origin_norm: [f32; 4],
    drag_start_pos: Pos2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragHandle {
    Move,
    New,
    TL,
    TR,
    BL,
    BR,
    T,
    B,
    L,
    R,
}

impl Default for CropModal {
    fn default() -> Self {
        Self {
            open: false,
            loading: false,
            applying: false,
            kind: CropKind::Image,
            path: String::new(),
            filename: String::new(),
            orig_w: 1,
            orig_h: 1,
            texture: None,
            vinyl: None,
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            x_text: "0".to_string(),
            y_text: "0".to_string(),
            w_text: "1".to_string(),
            h_text: "1".to_string(),
            aspect: AspectLock::Free,
            json_mode: "mask_edge".to_string(),
            replace_in_queue: true,
            result_banner: None,
            drag_mode: None,
            drag_origin_norm: [0.0, 0.0, 1.0, 1.0],
            drag_start_pos: Pos2::ZERO,
        }
    }
}

impl CropModal {
    pub fn open_for_image(&mut self, path: String, tex: TextureHandle, orig: [u32; 2]) {
        self.open = true;
        self.loading = false;
        self.applying = false;
        self.kind = CropKind::Image;
        self.filename = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&path)
            .to_string();
        self.path = path;
        self.texture = Some(tex);
        self.vinyl = None;
        self.result_banner = None;
        self.orig_w = orig[0].max(1);
        self.orig_h = orig[1].max(1);
        self.reset();
    }

    pub fn open_for_json(&mut self, path: String, tex: Option<TextureHandle>, orig: [u32; 2]) {
        self.open = true;
        self.loading = tex.is_none();
        self.applying = false;
        self.kind = CropKind::Json;
        self.filename = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&path)
            .to_string();
        self.path = path;
        self.texture = tex;
        self.vinyl = None;
        self.result_banner = None;
        self.orig_w = orig[0].max(1);
        self.orig_h = orig[1].max(1);
        self.reset();
    }

    /// Default full-bounds crop box covering the entire image or JSON canvas.
    pub fn reset(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
        self.w = 1.0;
        self.h = 1.0;
        self.drag_mode = None;
        if self.aspect != AspectLock::Free {
            self.enforce_aspect(DragHandle::BR);
        }
        self.sync_texts_from_norm();
    }

    pub fn sync_texts_from_norm(&mut self) {
        let [px_x, px_y, px_w, px_h] = self.pixel_rect();
        self.x_text = px_x.to_string();
        self.y_text = px_y.to_string();
        self.w_text = px_w.to_string();
        self.h_text = px_h.to_string();
    }

    fn apply_texts_to_norm(&mut self) {
        let ow = self.orig_w.max(1) as f32;
        let oh = self.orig_h.max(1) as f32;
        let px_x = self.x_text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, (ow - 1.0).max(0.0));
        let px_y = self.y_text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, (oh - 1.0).max(0.0));
        let px_w = self.w_text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(1.0).clamp(1.0, (ow - px_x).max(1.0));
        let px_h = self.h_text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(1.0).clamp(1.0, (oh - px_y).max(1.0));
        let min_n = 0.01_f32;
        self.x = (px_x / ow).clamp(0.0, 1.0 - min_n);
        self.y = (px_y / oh).clamp(0.0, 1.0 - min_n);
        let max_w = (1.0 - self.x).max(min_n);
        let max_h = (1.0 - self.y).max(min_n);
        self.w = (px_w / ow).clamp(min_n.min(max_w), max_w);
        self.h = (px_h / oh).clamp(min_n.min(max_h), max_h);
        if self.aspect != AspectLock::Free {
            self.enforce_aspect(DragHandle::BR);
        }
        self.sync_texts_from_norm();
    }

    pub fn pixel_rect(&self) -> [i32; 4] {
        let ow = self.orig_w.max(1) as i32;
        let oh = self.orig_h.max(1) as i32;
        let px_x = ((self.x * ow as f32).round() as i32).clamp(0, ow - 1);
        let px_y = ((self.y * oh as f32).round() as i32).clamp(0, oh - 1);
        let px_w = ((self.w * ow as f32).round() as i32).clamp(1, ow - px_x);
        let px_h = ((self.h * oh as f32).round() as i32).clamp(1, oh - px_y);
        [px_x, px_y, px_w, px_h]
    }

    fn target_aspect(&self) -> Option<f32> {
        match self.aspect {
            AspectLock::Free => None,
            AspectLock::Square => Some(1.0),
            AspectLock::Wide16x9 => Some(16.0 / 9.0),
            AspectLock::Ratio4x3 => Some(4.0 / 3.0),
            AspectLock::Ratio3x2 => Some(1.5),
        }
    }

    fn enforce_aspect(&mut self, anchor: DragHandle) {
        let Some(target_ratio) = self.target_aspect() else {
            return;
        };
        let ow = self.orig_w.max(1) as f32;
        let oh = self.orig_h.max(1) as f32;
        let min_px = 16.0_f32.min(ow).min(oh).max(1.0);
        let clamp_dim = |v: f32, hi: f32| -> f32 {
            let safe_hi = hi.max(min_px.min(hi.max(1.0)));
            v.clamp(min_px.min(safe_hi), safe_hi)
        };
        let mut px_x = (self.x * ow).clamp(0.0, (ow - min_px).max(0.0));
        let mut px_y = (self.y * oh).clamp(0.0, (oh - min_px).max(0.0));
        let mut px_w = (self.w * ow).max(min_px);
        let mut px_h = (self.h * oh).max(min_px);

        match anchor {
            DragHandle::T | DragHandle::B => {
                px_w = clamp_dim(px_h * target_ratio, ow);
                px_h = clamp_dim(px_w / target_ratio, oh);
                if px_x + px_w > ow {
                    px_x = (ow - px_w).max(0.0);
                }
            }
            DragHandle::TL => {
                let right = (px_x + px_w).clamp(min_px, ow);
                let bottom = (px_y + px_h).clamp(min_px, oh);
                px_h = clamp_dim(px_w / target_ratio, bottom);
                px_w = clamp_dim(px_h * target_ratio, right);
                px_x = (right - px_w).max(0.0);
                px_y = (bottom - px_h).max(0.0);
            }
            DragHandle::TR => {
                let bottom = (px_y + px_h).clamp(min_px, oh);
                px_h = clamp_dim(px_w / target_ratio, bottom);
                px_w = clamp_dim(px_h * target_ratio, (ow - px_x).max(1.0));
                px_y = (bottom - px_h).max(0.0);
            }
            DragHandle::BL => {
                let right = (px_x + px_w).clamp(min_px, ow);
                px_h = clamp_dim(px_w / target_ratio, (oh - px_y).max(1.0));
                px_w = clamp_dim(px_h * target_ratio, right);
                px_x = (right - px_w).max(0.0);
            }
            DragHandle::L => {
                let right = (px_x + px_w).clamp(min_px, ow);
                px_h = clamp_dim(px_w / target_ratio, (oh - px_y).max(1.0));
                px_w = clamp_dim(px_h * target_ratio, right);
                px_x = (right - px_w).max(0.0);
            }
            _ => {
                px_h = clamp_dim(px_w / target_ratio, (oh - px_y).max(1.0));
                px_w = clamp_dim(px_h * target_ratio, (ow - px_x).max(1.0));
            }
        }

        self.x = (px_x / ow).clamp(0.0, 1.0 - (min_px / ow).min(1.0));
        self.y = (px_y / oh).clamp(0.0, 1.0 - (min_px / oh).min(1.0));
        self.w = (px_w / ow).clamp(0.001, (1.0 - self.x).max(0.001));
        self.h = (px_h / oh).clamp(0.001, (1.0 - self.y).max(0.001));
    }
}

/// Estimates drawable layer count intersecting the crop box (matches `crop_modal.js:304-345`).
pub fn estimate_vector_layers(
    vinyl: &ParsedVinylJson,
    crop_x: f32,
    crop_y: f32,
    crop_w: f32,
    crop_h: f32,
    mode: &str,
) -> usize {
    let min_cx = crop_x;
    let min_cy = crop_y;
    let max_cx = crop_x + crop_w;
    let max_cy = crop_y + crop_h;

    let mut count = 0usize;
    for sh in &vinyl.shapes {
        let w = sh.w.abs();
        let h = sh.h.abs();
        let (hx, hy) = if sh.shape_type == 16 {
            let rot = (sh.rot_deg - 90.0).to_radians();
            let (s, c) = rot.sin_cos();
            ((h * c).hypot(w * s), (h * s).hypot(w * c))
        } else if sh.shape_type != 1 {
            let sk = sh.skew.abs();
            let b = 0.5 * (w + sk * h).hypot(h);
            (b, b)
        } else {
            (w * 0.5, h * 0.5)
        };
        let s_min_x = sh.x - hx;
        let s_max_x = sh.x + hx;
        let s_min_y = sh.y - hy;
        let s_max_y = sh.y + hy;

        if mode == "inside_only" {
            if s_min_x >= min_cx && s_max_x <= max_cx && s_min_y >= min_cy && s_max_y <= max_cy {
                count += 1;
            }
        } else if s_max_x >= min_cx && s_min_x <= max_cx && s_max_y >= min_cy && s_min_y <= max_cy {
            count += 1;
        }
    }
    count
}

fn hit_test_handle(p: Pos2, crop_rect: Rect) -> DragHandle {
    // 1. Generous 22px radius on all 4 corners (pick closest if overlapping)
    let corner_r = 22.0_f32;
    let corners = [
        (DragHandle::TL, crop_rect.left_top()),
        (DragHandle::TR, crop_rect.right_top()),
        (DragHandle::BL, crop_rect.left_bottom()),
        (DragHandle::BR, crop_rect.right_bottom()),
    ];
    let mut best_corner: Option<(DragHandle, f32)> = None;
    for (handle, pos) in corners {
        let d = p.distance(pos);
        if d <= corner_r && best_corner.map_or(true, |(_, bd)| d < bd) {
            best_corner = Some((handle, d));
        }
    }
    if let Some((h, _)) = best_corner {
        return h;
    }

    // 2. Generous 16px grab band along each of the 4 edges
    let edge_half = 8.0_f32;
    let on_x_span = p.x >= crop_rect.left() - edge_half && p.x <= crop_rect.right() + edge_half;
    let on_y_span = p.y >= crop_rect.top() - edge_half && p.y <= crop_rect.bottom() + edge_half;
    if on_x_span && (p.y - crop_rect.top()).abs() <= edge_half {
        return DragHandle::T;
    }
    if on_x_span && (p.y - crop_rect.bottom()).abs() <= edge_half {
        return DragHandle::B;
    }
    if on_y_span && (p.x - crop_rect.left()).abs() <= edge_half {
        return DragHandle::L;
    }
    if on_y_span && (p.x - crop_rect.right()).abs() <= edge_half {
        return DragHandle::R;
    }

    // 3. Inside crop rect -> Move
    if crop_rect.contains(p) {
        return DragHandle::Move;
    }
    // 4. Outside crop rect -> draw New crop box (matching old HTML `crop_modal.js`)
    DragHandle::New
}

fn cursor_for_handle(h: DragHandle, dragging: bool) -> CursorIcon {
    match h {
        DragHandle::TL | DragHandle::BR => CursorIcon::ResizeNwSe,
        DragHandle::TR | DragHandle::BL => CursorIcon::ResizeNeSw,
        DragHandle::T | DragHandle::B => CursorIcon::ResizeVertical,
        DragHandle::L | DragHandle::R => CursorIcon::ResizeHorizontal,
        DragHandle::Move => {
            if dragging {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            }
        }
        DragHandle::New => CursorIcon::Crosshair,
    }
}

pub enum CropAction {
    None,
    ApplyImage {
        path: String,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        replace: bool,
    },
    ApplyJson {
        path: String,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        mode: String,
    },
    OpenInImport {
        path: String,
        recommended_template: Option<u32>,
    },
}

pub fn draw(ctx: &egui::Context, theme: &Theme, state: &mut CropModal) -> CropAction {
    if !state.open {
        return CropAction::None;
    }
    let mut action = CropAction::None;
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    let screen = ctx.screen_rect();
    let max_outer = screen.shrink(20.0);
    let outer_w = (screen.width() - 40.0)
        .clamp(580.0, 1120.0)
        .min(max_outer.width());
    let outer_h = (screen.height() - 40.0)
        .clamp(480.0, 780.0)
        .min(max_outer.height());
    let win_size = Vec2::new((outer_w - 36.0).max(320.0), (outer_h - 36.0).max(260.0));

    egui::Area::new(egui::Id::new("crop_backdrop"))
        .fixed_pos(Pos2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 180));
            ui.allocate_rect(screen, Sense::click());
        });

    egui::Window::new("Crop")
        .id(egui::Id::new("crop_modal_win"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .frame(widgets::modal_frame(theme))
        .fixed_size(win_size)
        .show(ctx, |ui: &mut Ui| {
            let [px_x, px_y, px_w, px_h] = state.pixel_rect();
            let title = match state.kind {
                CropKind::Image => "Crop Image",
                CropKind::Json => "Crop Geometry JSON",
            };

            // Header: title + filename pill + live dims badge + close X
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .font(semibold_font(15.0))
                        .color(theme.text_primary),
                );
                if !state.filename.is_empty() {
                    widgets::truncated_badge_pill(
                        ui,
                        theme,
                        &state.filename,
                        240.0,
                        theme.text_muted,
                    );
                }
                let dims_txt = format!("{px_w}×{px_h} / {}×{}", state.orig_w, state.orig_h);
                widgets::badge_pill(ui, theme, &dims_txt, theme.accent);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::close_icon_button(ui, theme, 26.0).clicked() {
                        close = true;
                    }
                });
            });

            ui.add_space(6.0);

            // Toolbar: 5 aspect ratios + editable X/Y/W/H numeric inputs + Reset
            widgets::recessed_frame(theme).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let opts = [
                        (AspectLock::Free, "Free"),
                        (AspectLock::Square, "1:1"),
                        (AspectLock::Wide16x9, "16:9"),
                        (AspectLock::Ratio4x3, "4:3"),
                        (AspectLock::Ratio3x2, "3:2"),
                    ];
                    if widgets::segmented_control(
                        ui,
                        theme,
                        "crop_aspect_seg",
                        &opts,
                        &mut state.aspect,
                    ) {
                        state.enforce_aspect(DragHandle::BR);
                        state.sync_texts_from_norm();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if widgets::small_button(ui, theme, "Reset", true).clicked() {
                            state.reset();
                        }
                        let mut edited = false;
                        let h_resp =
                            widgets::styled_text_edit(ui, theme, &mut state.h_text, "H", true, 58.0);
                        ui.label(RichText::new("H").small().color(theme.text_muted));
                        let w_resp =
                            widgets::styled_text_edit(ui, theme, &mut state.w_text, "W", true, 58.0);
                        ui.label(RichText::new("W").small().color(theme.text_muted));
                        let y_resp =
                            widgets::styled_text_edit(ui, theme, &mut state.y_text, "Y", true, 58.0);
                        ui.label(RichText::new("Y").small().color(theme.text_muted));
                        let x_resp =
                            widgets::styled_text_edit(ui, theme, &mut state.x_text, "X", true, 58.0);
                        ui.label(RichText::new("X").small().color(theme.text_muted));
                        for r in [&x_resp, &y_resp, &w_resp, &h_resp] {
                            if r.lost_focus()
                                || (r.has_focus()
                                    && ctx.input(|i| i.key_pressed(egui::Key::Enter)))
                            {
                                edited = true;
                            }
                        }
                        if edited {
                            state.apply_texts_to_norm();
                        }
                    });
                });
            });

            ui.add_space(6.0);

            // Subbar: Image queue toggle OR JSON mode + live layer estimate
            widgets::recessed_frame(theme).show(ui, |ui| {
                match state.kind {
                    CropKind::Image => {
                        widgets::wrapped_checkbox(
                            ui,
                            theme,
                            &mut state.replace_in_queue,
                            "Replace original image in queue",
                        );
                    }
                    CropKind::Json => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Edge shapes:")
                                    .small()
                                    .color(theme.text_secondary),
                            );
                            let mode_lbl = match state.json_mode.as_str() {
                                "inside_only" => "Inside only (fewer layers)",
                                _ => "Keep edge shapes (FH6 boundary masked)",
                            };
                            egui::ComboBox::from_id_salt("crop_json_mode")
                                .selected_text(mode_lbl)
                                .width(268.0)
                                .show_ui(ui, |ui| {
                                    widgets::compact_popup_spacing(ui);
                                    ui.selectable_value(
                                        &mut state.json_mode,
                                        "mask_edge".to_string(),
                                        "Keep edge shapes (FH6 boundary masked)",
                                    );
                                    ui.selectable_value(
                                        &mut state.json_mode,
                                        "inside_only".to_string(),
                                        "Inside only (fewer layers)",
                                    );
                                });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(vinyl) = &state.vinyl {
                                    let total_orig = vinyl.shapes.len();
                                    let est = estimate_vector_layers(
                                        vinyl,
                                        px_x as f32,
                                        px_y as f32,
                                        px_w as f32,
                                        px_h as f32,
                                        &state.json_mode,
                                    );
                                    let bg_layers = if vinyl.bg[3] > 0 { 1 } else { 0 };
                                    let with_masks = est + bg_layers + 4;
                                    let tmpl_txt = match recommend_template(with_masks) {
                                        Some(t) => format!("{t} template"),
                                        None => ">3000 (over limit)".to_string(),
                                    };
                                    let bg_note = if bg_layers > 0 { "+1 bg " } else { "" };
                                    let est_txt = format!(
                                        "~{est} / {total_orig} drawable ({bg_note}+4 masks = {with_masks} total • {tmpl_txt})"
                                    );
                                    let col = if with_masks > 3000 {
                                        theme.amber
                                    } else {
                                        theme.text_secondary
                                    };
                                    widgets::badge_pill(ui, theme, &est_txt, col);
                                } else {
                                    widgets::badge_pill(
                                        ui,
                                        theme,
                                        "Layer estimate calculated on save",
                                        theme.text_muted,
                                    );
                                }
                            });
                        });
                    }
                }
            });

            ui.add_space(6.0);

            let banner_reserve = if state.result_banner.is_some() {
                64.0
            } else {
                0.0
            };

            widgets::recessed_frame(theme).show(ui, |ui| {
                let avail = Vec2::new(
                    ui.available_width().max(200.0),
                    (ui.available_height() - 52.0 - banner_reserve).max(200.0),
                );
                let (stage_rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
                let painter = ui.painter().with_clip_rect(stage_rect);

                // Keep a 24px margin around the image so 100% crop corner handles remain
                // completely inside stage_rect and effortless to grab.
                let inner_stage = stage_rect.shrink(24.0);
                let img_rect = if let Some(tex) = &state.texture {
                    let s = tex.size_vec2();
                    let scale = (inner_stage.width().max(40.0) / s.x.max(1.0))
                        .min(inner_stage.height().max(40.0) / s.y.max(1.0));
                    let r = Rect::from_center_size(inner_stage.center(), s * scale);
                    image_util::draw_checkerboard(&painter, r, 10.0);
                    painter.image(
                        tex.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    r
                } else {
                    image_util::draw_checkerboard(&painter, inner_stage, 12.0);
                    let msg = if state.loading {
                        "Rendering JSON preview..."
                    } else {
                        "Preview unavailable"
                    };
                    painter.text(
                        inner_stage.center(),
                        Align2::CENTER_CENTER,
                        msg,
                        egui::FontId::proportional(13.0),
                        theme.text_muted,
                    );
                    inner_stage
                };

                let crop_rect = Rect::from_min_size(
                    Pos2::new(
                        img_rect.left() + state.x * img_rect.width(),
                        img_rect.top() + state.y * img_rect.height(),
                    ),
                    Vec2::new(state.w * img_rect.width(), state.h * img_rect.height()),
                );

                // Use press_origin for reliable handle grabbing even on quick mouse flicks
                if resp.drag_started() {
                    let p_opt = ctx
                        .input(|i| i.pointer.press_origin())
                        .or_else(|| resp.interact_pointer_pos());
                    if let Some(p) = p_opt {
                        state.drag_start_pos = p;
                        state.drag_origin_norm = [state.x, state.y, state.w, state.h];
                        state.drag_mode = Some(hit_test_handle(p, crop_rect));
                    }
                }
                if resp.dragged() {
                    if let (Some(mode), Some(p)) = (state.drag_mode, resp.interact_pointer_pos()) {
                        let iw = img_rect.width().max(1.0);
                        let ih = img_rect.height().max(1.0);
                        let dx = (p.x - state.drag_start_pos.x) / iw;
                        let dy = (p.y - state.drag_start_pos.y) / ih;
                        let [ox, oy, ow, oh] = state.drag_origin_norm;
                        let min_sz = 0.04_f32;
                        let clamp_lo = |val: f32, hi: f32| val.clamp(0.0, hi.max(0.0));
                        let clamp_sz = |val: f32, max_sz: f32| {
                            let hi = max_sz.max(0.001);
                            val.clamp(min_sz.min(hi), hi)
                        };
                        match mode {
                            DragHandle::Move => {
                                state.x = clamp_lo(ox + dx, 1.0 - ow);
                                state.y = clamp_lo(oy + dy, 1.0 - oh);
                            }
                            DragHandle::New => {
                                let sx = ((state.drag_start_pos.x - img_rect.left()) / iw)
                                    .clamp(0.0, 1.0);
                                let sy = ((state.drag_start_pos.y - img_rect.top()) / ih)
                                    .clamp(0.0, 1.0);
                                let ex = ((p.x - img_rect.left()) / iw).clamp(0.0, 1.0);
                                let ey = ((p.y - img_rect.top()) / ih).clamp(0.0, 1.0);
                                let nx = sx.min(ex).min(1.0 - min_sz);
                                let ny = sy.min(ey).min(1.0 - min_sz);
                                state.x = nx;
                                state.y = ny;
                                state.w = clamp_sz((ex - sx).abs(), 1.0 - nx);
                                state.h = clamp_sz((ey - sy).abs(), 1.0 - ny);
                            }
                            DragHandle::TL => {
                                let eff_min = min_sz.min(ow);
                                let eff_min_y = min_sz.min(oh);
                                let nx = clamp_lo(ox + dx, ox + ow - eff_min);
                                let ny = clamp_lo(oy + dy, oy + oh - eff_min_y);
                                state.w = ow - (nx - ox);
                                state.h = oh - (ny - oy);
                                state.x = nx;
                                state.y = ny;
                            }
                            DragHandle::TR => {
                                let eff_min_y = min_sz.min(oh);
                                let ny = clamp_lo(oy + dy, oy + oh - eff_min_y);
                                state.w = clamp_sz(ow + dx, 1.0 - ox);
                                state.h = oh - (ny - oy);
                                state.y = ny;
                            }
                            DragHandle::BL => {
                                let eff_min = min_sz.min(ow);
                                let nx = clamp_lo(ox + dx, ox + ow - eff_min);
                                state.w = ow - (nx - ox);
                                state.h = clamp_sz(oh + dy, 1.0 - oy);
                                state.x = nx;
                            }
                            DragHandle::BR => {
                                state.w = clamp_sz(ow + dx, 1.0 - ox);
                                state.h = clamp_sz(oh + dy, 1.0 - oy);
                            }
                            DragHandle::T => {
                                let eff_min_y = min_sz.min(oh);
                                let ny = clamp_lo(oy + dy, oy + oh - eff_min_y);
                                state.h = oh - (ny - oy);
                                state.y = ny;
                            }
                            DragHandle::B => {
                                state.h = clamp_sz(oh + dy, 1.0 - oy);
                            }
                            DragHandle::L => {
                                let eff_min = min_sz.min(ow);
                                let nx = clamp_lo(ox + dx, ox + ow - eff_min);
                                state.w = ow - (nx - ox);
                                state.x = nx;
                            }
                            DragHandle::R => {
                                state.w = clamp_sz(ow + dx, 1.0 - ox);
                            }
                        }
                        if mode != DragHandle::Move {
                            state.enforce_aspect(mode);
                        }
                        state.sync_texts_from_norm();
                    }
                }
                if resp.drag_stopped() {
                    state.drag_mode = None;
                }

                // Cursor feedback
                let active_handle = state
                    .drag_mode
                    .or_else(|| resp.hover_pos().map(|pos| hit_test_handle(pos, crop_rect)));
                if let Some(h) = active_handle {
                    ctx.set_cursor_icon(cursor_for_handle(h, state.drag_mode.is_some()));
                }

                // Dim outside crop
                let dim = Color32::from_rgba_unmultiplied(0, 0, 0, 145);
                painter.rect_filled(
                    Rect::from_min_max(img_rect.min, Pos2::new(img_rect.right(), crop_rect.top())),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(img_rect.left(), crop_rect.bottom()),
                        img_rect.max,
                    ),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(img_rect.left(), crop_rect.top()),
                        Pos2::new(crop_rect.left(), crop_rect.bottom()),
                    ),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(crop_rect.right(), crop_rect.top()),
                        Pos2::new(img_rect.right(), crop_rect.bottom()),
                    ),
                    0.0,
                    dim,
                );

                // Rule-of-thirds overlay inside crop rect
                let thirds_col = Color32::from_rgba_premultiplied(120, 125, 138, 60);
                for i in 1..=2 {
                    let f = i as f32 / 3.0;
                    let gx = crop_rect.left() + crop_rect.width() * f;
                    let gy = crop_rect.top() + crop_rect.height() * f;
                    painter.line_segment(
                        [
                            Pos2::new(gx, crop_rect.top()),
                            Pos2::new(gx, crop_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, thirds_col),
                    );
                    painter.line_segment(
                        [
                            Pos2::new(crop_rect.left(), gy),
                            Pos2::new(crop_rect.right(), gy),
                        ],
                        Stroke::new(1.0_f32, thirds_col),
                    );
                }

                // Border + 8 crisp, easy-to-grab handles
                painter.rect_stroke(
                    crop_rect,
                    0.0,
                    Stroke::new(2.0_f32, theme.accent),
                    StrokeKind::Inside,
                );

                let corner_pts = [
                    (DragHandle::TL, crop_rect.left_top()),
                    (DragHandle::TR, crop_rect.right_top()),
                    (DragHandle::BL, crop_rect.left_bottom()),
                    (DragHandle::BR, crop_rect.right_bottom()),
                ];
                for (h, c) in corner_pts {
                    let hot = active_handle == Some(h);
                    let sz = if hot { 15.0 } else { 12.0 };
                    let r = Rect::from_center_size(c, Vec2::splat(sz));
                    if hot {
                        painter.rect_filled(
                            r.expand(3.0),
                            CornerRadius::same(4),
                            Color32::from_rgba_unmultiplied(
                                theme.accent.r(),
                                theme.accent.g(),
                                theme.accent.b(),
                                80,
                            ),
                        );
                    }
                    painter.rect_filled(r, CornerRadius::same(3), Color32::WHITE);
                    painter.rect_stroke(
                        r,
                        CornerRadius::same(3),
                        Stroke::new(2.0_f32, theme.accent),
                        StrokeKind::Inside,
                    );
                }

                let edge_pts = [
                    (DragHandle::T, crop_rect.center_top(), Vec2::new(18.0, 6.0)),
                    (DragHandle::B, crop_rect.center_bottom(), Vec2::new(18.0, 6.0)),
                    (DragHandle::L, crop_rect.left_center(), Vec2::new(6.0, 18.0)),
                    (DragHandle::R, crop_rect.right_center(), Vec2::new(6.0, 18.0)),
                ];
                for (h, c, sz) in edge_pts {
                    let hot = active_handle == Some(h);
                    let draw_sz = if hot { sz * 1.15 } else { sz };
                    let r = Rect::from_center_size(c, draw_sz);
                    painter.rect_filled(
                        r,
                        CornerRadius::same(3),
                        if hot { Color32::WHITE } else { theme.accent },
                    );
                    painter.rect_stroke(
                        r,
                        CornerRadius::same(3),
                        Stroke::new(1.5_f32, theme.accent),
                        StrokeKind::Inside,
                    );
                }
            });

            // Result banner (post JSON crop save or error)
            if let Some(banner) = state.result_banner.clone() {
                ui.add_space(6.0);
                match banner {
                    CropBanner::OkJson {
                        output_path,
                        title,
                        details,
                        recommended_template,
                    } => {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_premultiplied(14, 42, 26, 220))
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_premultiplied(48, 209, 88, 120),
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let btn_reserve = 132.0;
                                    let text_w = (ui.available_width() - btn_reserve).max(120.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, 42.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_max_width(text_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(title)
                                                        .font(semibold_font(12.2))
                                                        .color(Color32::from_rgb(0xd1, 0xfa, 0xe5)),
                                                )
                                                .wrap(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(details)
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(Color32::from_rgb(0xa7, 0xf3, 0xd0)),
                                                )
                                                .wrap(),
                                            );
                                        },
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::primary_button(
                                                ui,
                                                theme,
                                                "Open in Import",
                                                true,
                                            )
                                            .clicked()
                                            {
                                                action = CropAction::OpenInImport {
                                                    path: output_path.clone(),
                                                    recommended_template,
                                                };
                                                close = true;
                                            }
                                        },
                                    );
                                });
                            });
                    }
                    CropBanner::Error(err) => {
                        egui::Frame::new()
                            .fill(theme.coral_bg)
                            .stroke(Stroke::new(1.0_f32, theme.coral_border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("Crop failed: {err}"))
                                        .small()
                                        .color(theme.coral_text),
                                );
                            });
                    }
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_save = !state.applying && !state.loading && state.texture.is_some();
                    let save_lbl = if state.applying {
                        "Saving..."
                    } else {
                        "Save Crop"
                    };
                    if widgets::primary_button(ui, theme, save_lbl, can_save).clicked() {
                        let [px_x, px_y, px_w, px_h] = state.pixel_rect();
                        state.result_banner = None;
                        state.applying = true;
                        action = match state.kind {
                            CropKind::Image => CropAction::ApplyImage {
                                path: state.path.clone(),
                                x: px_x,
                                y: px_y,
                                w: px_w,
                                h: px_h,
                                replace: state.replace_in_queue,
                            },
                            CropKind::Json => CropAction::ApplyJson {
                                path: state.path.clone(),
                                x: px_x,
                                y: px_y,
                                w: px_w,
                                h: px_h,
                                mode: state.json_mode.clone(),
                            },
                        };
                    }
                    if widgets::secondary_button(ui, theme, "Close", true).clicked() {
                        close = true;
                    }
                });
            });
        });

    if close {
        state.open = false;
        state.texture = None;
        state.vinyl = None;
        state.drag_mode = None;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json_renderer::VinylShape;

    #[test]
    fn recommend_template_matches_html_thresholds() {
        assert_eq!(recommend_template(10), Some(100));
        assert_eq!(recommend_template(100), Some(100));
        assert_eq!(recommend_template(450), Some(500));
        assert_eq!(recommend_template(1800), Some(2000));
        assert_eq!(recommend_template(3000), Some(3000));
        assert_eq!(recommend_template(3001), None);
    }

    #[test]
    fn estimate_vector_layers_distinguishes_mask_edge_and_inside_only() {
        let vinyl = ParsedVinylJson {
            width: 200,
            height: 200,
            bg: [0, 0, 0, 255],
            shapes: vec![
                // Fully inside [50..150, 50..150]
                VinylShape {
                    shape_type: 1,
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255,
                    x: 100.0,
                    y: 100.0,
                    w: 20.0,
                    h: 20.0,
                    rot_deg: 0.0,
                    skew: 0.0,
                },
                // Crosses left boundary x=50
                VinylShape {
                    shape_type: 1,
                    r: 0,
                    g: 255,
                    b: 0,
                    a: 255,
                    x: 50.0,
                    y: 100.0,
                    w: 30.0,
                    h: 20.0,
                    rot_deg: 0.0,
                    skew: 0.0,
                },
                // Completely outside
                VinylShape {
                    shape_type: 1,
                    r: 0,
                    g: 0,
                    b: 255,
                    a: 255,
                    x: 10.0,
                    y: 10.0,
                    w: 10.0,
                    h: 10.0,
                    rot_deg: 0.0,
                    skew: 0.0,
                },
            ],
        };
        assert_eq!(
            estimate_vector_layers(&vinyl, 50.0, 50.0, 100.0, 100.0, "mask_edge"),
            2
        );
        assert_eq!(
            estimate_vector_layers(&vinyl, 50.0, 50.0, 100.0, 100.0, "inside_only"),
            1
        );
    }

    #[test]
    fn hit_test_covers_corners_edges_move_and_new() {
        let r = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 300.0));
        assert_eq!(hit_test_handle(Pos2::new(112.0, 110.0), r), DragHandle::TL);
        assert_eq!(hit_test_handle(Pos2::new(295.0, 295.0), r), DragHandle::BR);
        assert_eq!(hit_test_handle(Pos2::new(200.0, 103.0), r), DragHandle::T);
        assert_eq!(hit_test_handle(Pos2::new(102.0, 200.0), r), DragHandle::L);
        assert_eq!(hit_test_handle(Pos2::new(200.0, 200.0), r), DragHandle::Move);
        assert_eq!(hit_test_handle(Pos2::new(20.0, 20.0), r), DragHandle::New);
    }
}
