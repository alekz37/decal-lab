use crate::tabs::generate::SettingProfile;
use crate::theme::{Theme, SHELL_GAP, SPLIT_GAP};
use crate::widgets;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct RegionCheckpoint {
    pub index: usize,
    pub label: String,
}

pub struct RegionState {
    pub image_path: String,
    pub image_size: [u32; 2],
    pub texture: Option<TextureHandle>,
    pub selected_profile_idx: usize,
    pub polygon: Vec<[f32; 2]>, // normalized 0..1
    pub closed: bool,
    pub dragging_vertex: Option<usize>,
    pub pass_layers: String,
    pub checkpoints: Vec<RegionCheckpoint>,
    pub running: bool,
    pub first_pass_done: bool,
    pub status: String,
}

impl Default for RegionState {
    fn default() -> Self {
        Self {
            image_path: String::new(),
            image_size: [1, 1],
            texture: None,
            selected_profile_idx: 3,
            polygon: Vec::new(),
            closed: false,
            dragging_vertex: None,
            pass_layers: "300".to_string(),
            checkpoints: Vec::new(),
            running: false,
            first_pass_done: false,
            status: "Pick an image to start Region Paint.".to_string(),
        }
    }
}

pub enum RegionAction {
    Call { method: &'static str, args: Value },
}

/// Ear-clipping triangulation for simple (possibly concave) polygons.
fn triangulate(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let ccw = area > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for k in 0..m {
            let (ia, ib, ic) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            let cr = cross(a, b, c);
            if (cr > 0.0) != ccw || cr.abs() < 1e-6 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let p = pts[j];
                let d1 = cross(a, b, p);
                let d2 = cross(b, c, p);
                let d3 = cross(c, a, p);
                let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                !(has_neg && has_pos)
            });
            if !inside {
                out.push([ia, ib, ic]);
                idx.remove(k);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

pub fn draw(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut RegionState,
    profiles: &[SettingProfile],
    actions: &mut Vec<RegionAction>,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height().max(220.0);

    match widgets::compute_split_layout(total_w, total_h, 280.0, 180.0) {
        widgets::SplitLayout::SideBySide { left_w, right_w } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SPLIT_GAP;
                draw_controls(ui, theme, state, profiles, left_w, total_h, actions);
                draw_canvas(ui, theme, state, right_w, total_h);
            });
        }
        widgets::SplitLayout::Stacked {
            width,
            preview_h,
            controls_h,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPLIT_GAP;
                draw_canvas(ui, theme, state, width, preview_h);
                draw_controls(ui, theme, state, profiles, width, controls_h, actions);
            });
        }
    }
}

fn draw_controls(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut RegionState,
    profiles: &[SettingProfile],
    left_w: f32,
    total_h: f32,
    actions: &mut Vec<RegionAction>,
) {
    let card_outer_w = (left_w - 10.0).max(120.0);

    // Left column: controls (scrollable so nothing clips on shorter screens)
    ui.allocate_ui_with_layout(
        egui::vec2(left_w, total_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_max_width(left_w);
            egui::ScrollArea::vertical()
                .id_salt("reg_left_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                    widgets::card_header_actions(ui, theme, "Region Paint", |ui| {
                        if widgets::small_button(ui, theme, "Pick image", true).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "bmp"])
                                .pick_file()
                            {
                                let path_str = p.to_string_lossy().to_string();
                                state.polygon.clear();
                                state.closed = false;
                                state.checkpoints.clear();
                                state.first_pass_done = false;
                                actions.push(RegionAction::Call {
                                    method: "region_set_image",
                                    args: json!([path_str]),
                                });
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new(&state.status).small().color(theme.text_secondary));
                    ui.add_space(8.0);
                    if !profiles.is_empty() {
                        if state.selected_profile_idx >= profiles.len() {
                            state.selected_profile_idx = 0;
                        }
                        let sel_label = profiles[state.selected_profile_idx].label.as_str();
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - if widgets::preset_info_tooltip(sel_label).is_some() { 22.0 } else { 0.0 }).max(80.0);
                            egui::ComboBox::from_id_salt("reg_profile")
                                .selected_text(sel_label)
                                .width(w)
                                .show_ui(ui, |ui| {
                                    widgets::compact_popup_spacing(ui);
                                    for (i, p) in profiles.iter().enumerate() {
                                        ui.selectable_value(&mut state.selected_profile_idx, i, &p.label);
                                    }
                                });
                            widgets::preset_info_badge(ui, theme, sel_label);
                        });
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let has_img = !state.image_path.is_empty();
                        if widgets::primary_button(
                            ui,
                            theme,
                            "First Pass",
                            has_img && !state.running,
                        )
                        .clicked()
                        {
                            let prof_label = profiles
                                .get(state.selected_profile_idx)
                                .map(|p| p.label.clone())
                                .unwrap_or_default();
                            state.running = true;
                            actions.push(RegionAction::Call {
                                method: "region_start_first_pass",
                                args: json!([{ "profile_label": prof_label }]),
                            });
                        }
                        if widgets::danger_button(ui, theme, "Stop", state.running).clicked() {
                            actions.push(RegionAction::Call {
                                method: "region_stop",
                                args: json!([]),
                            });
                        }
                    });
                });

                ui.add_space(SHELL_GAP);

                widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                    widgets::card_header(ui, theme, "Polygon Region", |_| {});
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Click on the canvas to place vertices. Click the first vertex (or right-click) to close. Drag vertices to adjust.")
                            .small()
                            .color(theme.text_muted),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Vertices:").small().color(theme.text_secondary));
                        ui.label(
                            RichText::new(format!(
                                "{}{}",
                                state.polygon.len(),
                                if state.closed { " (closed)" } else { "" }
                            ))
                            .monospace()
                            .size(11.5)
                            .color(if state.closed {
                                theme.emerald
                            } else {
                                theme.text_primary
                            }),
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if widgets::small_button(ui, theme, "Undo vertex", !state.polygon.is_empty()).clicked() {
                            state.polygon.pop();
                            if state.polygon.len() < 3 {
                                state.closed = false;
                            }
                        }
                        if widgets::small_button(ui, theme, "Close", state.polygon.len() >= 3 && !state.closed).clicked() {
                            state.closed = true;
                        }
                        if widgets::small_button(ui, theme, "Clear", !state.polygon.is_empty()).clicked() {
                            state.polygon.clear();
                            state.closed = false;
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Pass layers").small().color(theme.text_secondary));
                        widgets::styled_text_edit(ui, theme, &mut state.pass_layers, "300", true, 84.0);
                    });
                    ui.add_space(6.0);
                    let can_pass = !state.running
                        && !state.image_path.is_empty()
                        && state.first_pass_done
                        && state.closed
                        && state.polygon.len() >= 3;
                    if widgets::primary_button(ui, theme, "Run Region Pass", can_pass).clicked() {
                        let pts: Vec<Value> = state
                            .polygon
                            .iter()
                            .map(|[x, y]| json!([x, y]))
                            .collect();
                        let layers: u32 = state.pass_layers.trim().parse().ok().filter(|n| *n > 0).unwrap_or(300);
                        let prof_label = profiles
                            .get(state.selected_profile_idx)
                            .map(|p| p.label.clone())
                            .unwrap_or_default();
                        state.running = true;
                        actions.push(RegionAction::Call {
                            method: "region_start_pass",
                            args: json!([{
                                "profile_label": prof_label,
                                "points": pts,
                                "layers": layers,
                                "normalized": true,
                            }]),
                        });
                    }
                });

                ui.add_space(SHELL_GAP);

                widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                    widgets::card_header_actions(ui, theme, "Checkpoints & Save", |ui| {
                        if widgets::small_button(ui, theme, "Folder", true).clicked() {
                            actions.push(RegionAction::Call {
                                method: "region_open_result_folder",
                                args: json!([]),
                            });
                        }
                    });
                    ui.add_space(6.0);
                    if !state.checkpoints.is_empty() {
                        egui::ScrollArea::vertical()
                            .id_salt("reg_ckpts")
                            .max_height(100.0)
                            .show(ui, |ui| {
                                for ck in &state.checkpoints {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&ck.label).small().monospace());
                                        if widgets::small_button(ui, theme, "Restore", !state.running).clicked() {
                                            actions.push(RegionAction::Call {
                                                method: "region_restore_checkpoint",
                                                args: json!([ck.index]),
                                            });
                                        }
                                    });
                                }
                            });
                        ui.add_space(6.0);
                    }
                    if widgets::secondary_button(
                        ui,
                        theme,
                        "Save Result JSON",
                        !state.image_path.is_empty(),
                    )
                    .clicked()
                    {
                        if let Some(save_path) = rfd::FileDialog::new()
                            .add_filter("Geometry JSON", &["json"])
                            .set_file_name("region_paint.json")
                            .save_file()
                        {
                            actions.push(RegionAction::Call {
                                method: "region_save_result_json",
                                args: json!([save_path.to_string_lossy().to_string()]),
                            });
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
    state: &mut RegionState,
    right_w: f32,
    total_h: f32,
) {
    // Right column: strictly bounded Interactive polygon canvas
    widgets::bounded_right_card(ui, theme, Vec2::new(right_w, total_h), |ui, inner_rect| {
            widgets::card_header(ui, theme, "Region Canvas", |_| {});
            ui.add_space(6.0);
            let avail_h = (inner_rect.bottom() - ui.cursor().top()).max(120.0);
            let avail = Vec2::new(inner_rect.width(), avail_h);
            let (canvas_rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
            let cr = egui::CornerRadius::same(12);
            let painter = ui.painter().with_clip_rect(canvas_rect);
            painter.rect_filled(canvas_rect, cr, theme.stage_bg);
            painter.rect_stroke(canvas_rect, cr, theme.border_stroke(), egui::StrokeKind::Inside);

                let img_rect = if let Some(tex) = &state.texture {
                    let s = tex.size_vec2();
                    let scale = ((canvas_rect.width() - 16.0) / s.x.max(1.0))
                        .min((canvas_rect.height() - 16.0) / s.y.max(1.0))
                        .min(1.0)
                        .max(0.05);
                    let r = Rect::from_center_size(canvas_rect.center(), s * scale);
                    painter.image(
                        tex.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    r
                } else {
                    painter.text(
                        canvas_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Pick an image to draw polygon regions",
                        egui::FontId::proportional(13.0),
                        theme.text_muted,
                    );
                    return;
                };

                // Helper conversions
                let to_screen = |pt: [f32; 2]| -> Pos2 {
                    Pos2::new(
                        img_rect.left() + pt[0] * img_rect.width(),
                        img_rect.top() + pt[1] * img_rect.height(),
                    )
                };
                let to_norm = |p: Pos2| -> [f32; 2] {
                    [
                        ((p.x - img_rect.left()) / img_rect.width().max(1.0)).clamp(0.0, 1.0),
                        ((p.y - img_rect.top()) / img_rect.height().max(1.0)).clamp(0.0, 1.0),
                    ]
                };

                // Vertex drag hit-testing
                if resp.drag_started() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        state.dragging_vertex = state.polygon.iter().position(|pt| {
                            to_screen(*pt).distance(pos) < 12.0
                        });
                    }
                }
                if resp.dragged() {
                    if let (Some(idx), Some(pos)) = (state.dragging_vertex, resp.interact_pointer_pos()) {
                        if let Some(v) = state.polygon.get_mut(idx) {
                            *v = to_norm(pos);
                        }
                    }
                }
                if resp.drag_stopped() {
                    state.dragging_vertex = None;
                }

                // Right-click closes polygon
                if resp.secondary_clicked() && state.polygon.len() >= 3 {
                    state.closed = true;
                }

                // Left-click adds vertex or closes on first vertex
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if img_rect.contains(pos) {
                            let hit_first = state.polygon.len() >= 3
                                && !state.closed
                                && to_screen(state.polygon[0]).distance(pos) < 14.0;
                            if hit_first {
                                state.closed = true;
                            } else if !state.closed {
                                state.polygon.push(to_norm(pos));
                            }
                        }
                    }
                }

                // Render polygon overlay
                if !state.polygon.is_empty() {
                    let pts: Vec<Pos2> = state.polygon.iter().map(|p| to_screen(*p)).collect();
                    if state.closed && pts.len() >= 3 {
                        let fill = Color32::from_rgba_unmultiplied(
                            theme.accent.r(),
                            theme.accent.g(),
                            theme.accent.b(),
                            44,
                        );
                        let mut mesh = egui::epaint::Mesh::default();
                        for p in &pts {
                            mesh.colored_vertex(*p, fill);
                        }
                        for [a, b, c] in triangulate(&pts) {
                            mesh.add_triangle(a as u32, b as u32, c as u32);
                        }
                        painter.add(egui::Shape::mesh(mesh));
                        painter.add(egui::Shape::closed_line(
                            pts.clone(),
                            Stroke::new(2.0_f32, theme.accent),
                        ));
                    } else {
                        for pair in pts.windows(2) {
                            painter.line_segment([pair[0], pair[1]], Stroke::new(2.0_f32, theme.accent));
                        }
                    }
                    for (i, p) in pts.iter().enumerate() {
                        let col = if i == 0 && !state.closed {
                            theme.amber
                        } else {
                            Color32::WHITE
                        };
                        painter.circle_filled(*p, 5.5, col);
                        painter.circle_stroke(*p, 5.5, Stroke::new(1.5_f32, theme.accent));
                    }
                }
        });
}
