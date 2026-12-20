use crate::json_renderer::ParsedVinylJson;
use crate::theme::{Theme, SHELL_GAP, SPLIT_GAP};
use crate::widgets;
use egui::{CornerRadius, RichText, Sense, StrokeKind, TextureHandle, Ui, Vec2};
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct JsonEntry {
    pub path: String,
    pub name: String,
}

pub struct ImportState {
    pub game_profiles: Vec<String>,
    pub selected_game: String,
    pub layer_count: String,
    pub show_advanced: bool,
    pub count_address: String,
    pub table_address: String,
    pub json_files: Vec<JsonEntry>,
    pub selected_json: Option<String>,
    pub preview_texture: Option<TextureHandle>,
    pub preview_vinyl: Option<Arc<ParsedVinylJson>>,
    pub preview_requested_for: Option<String>,
    pub preview_label: String,
    pub layer_count_error: bool,
    pub preview_bg: widgets::PreviewBgMode,
    pub preview_custom_rgb: [u8; 3],
}

impl Default for ImportState {
    fn default() -> Self {
        Self {
            game_profiles: vec!["fh6".to_string()],
            selected_game: "fh6".to_string(),
            layer_count: String::new(),
            show_advanced: false,
            count_address: String::new(),
            table_address: String::new(),
            json_files: Vec::new(),
            selected_json: None,
            preview_texture: None,
            preview_vinyl: None,
            preview_requested_for: None,
            preview_label: String::new(),
            layer_count_error: false,
            preview_bg: widgets::PreviewBgMode::Checker,
            preview_custom_rgb: [0x24, 0x63, 0xeb],
        }
    }
}

pub enum ImportAction {
    Call { method: &'static str, args: Value },
    SelectJson(String),
    OpenInGamePreview(String),
    OpenCropJson(String),
}

pub fn draw(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut ImportState,
    selected_pid: &str,
    has_process: bool,
    is_admin: bool,
    actions: &mut Vec<ImportAction>,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height().max(220.0);

    match widgets::compute_split_layout(total_w, total_h, 300.0, 200.0) {
        widgets::SplitLayout::SideBySide { left_w, right_w } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SPLIT_GAP;
                draw_controls(ui, theme, state, selected_pid, has_process, is_admin, left_w, total_h, actions);
                draw_preview(ui, theme, state, right_w, total_h, actions);
            });
        }
        widgets::SplitLayout::Stacked {
            width,
            preview_h,
            controls_h,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPLIT_GAP;
                draw_preview(ui, theme, state, width, preview_h, actions);
                draw_controls(ui, theme, state, selected_pid, has_process, is_admin, width, controls_h, actions);
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_controls(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut ImportState,
    selected_pid: &str,
    has_process: bool,
    is_admin: bool,
    left_w: f32,
    total_h: f32,
    actions: &mut Vec<ImportAction>,
) {
    let scroll_bar_reserve = 10.0;
    let card_outer_w = (left_w - scroll_bar_reserve).max(120.0);
    let queue_max_h = (total_h * 0.28).clamp(110.0, 240.0);

    // Left column: scrollable cards + pinned sticky action dock
    ui.allocate_ui_with_layout(
        egui::vec2(left_w, total_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_max_width(left_w);
            let action_bar_h = 58.0;
            let scroll_h = (total_h - action_bar_h - SHELL_GAP).max(80.0);

            ui.allocate_ui(Vec2::new(left_w, scroll_h), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("import_left")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Step 1: Game
                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header_actions(ui, theme, "Step 1 - Game", |ui| {
                                if widgets::small_button(ui, theme, "Refresh", true).clicked() {
                                    actions.push(ImportAction::Call {
                                        method: "refresh_processes",
                                        args: json!([]),
                                    });
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Profile")
                                            .color(theme.text_secondary)
                                            .small(),
                                    );
                                    egui::ComboBox::from_id_salt("imp_game_profile")
                                        .selected_text(&state.selected_game)
                                        .width(96.0)
                                        .show_ui(ui, |ui| {
                                            widgets::compact_popup_spacing(ui);
                                            for g in &state.game_profiles {
                                                ui.selectable_value(
                                                    &mut state.selected_game,
                                                    g.clone(),
                                                    g,
                                                );
                                            }
                                        });
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("PID").color(theme.text_secondary).small(),
                                    );
                                    ui.label(
                                        RichText::new(if has_process {
                                            selected_pid
                                        } else {
                                            "No game"
                                        })
                                        .monospace()
                                        .size(11.0)
                                        .color(if has_process {
                                            theme.emerald
                                        } else {
                                            theme.text_muted
                                        }),
                                    );
                                });
                                if !is_admin {
                                    ui.add_space(5.0);
                                    ui.label(
                                        RichText::new(
                                            "Note: run as Administrator if FH6 memory access is denied.",
                                        )
                                        .small()
                                        .color(theme.amber),
                                    );
                                }
                            });

                            ui.add_space(SHELL_GAP);

                            // Step 2: Template
                            widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                                widgets::card_header(ui, theme, "Step 2 - Template", |_| {});
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Enter the exact layer count shown by your ungrouped in-game template.",
                                    )
                                    .small()
                                    .color(theme.text_secondary),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Template layer count")
                                        .small()
                                        .color(theme.text_secondary),
                                );
                                ui.add_space(2.0);
                                let resp = widgets::styled_text_edit(
                                    ui,
                                    theme,
                                    &mut state.layer_count,
                                    "e.g. 3000",
                                    true,
                                    f32::INFINITY,
                                );
                                if resp.changed() {
                                    state.layer_count_error = false;
                                }
                                if state.layer_count_error {
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new("Template layer count is required.")
                                            .small()
                                            .color(theme.coral),
                                    );
                                }
                            });

                            ui.add_space(SHELL_GAP);

                            // Step 3: JSON Files
                            widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                                widgets::card_header_actions(ui, theme, "Step 3 - JSON Files", |ui| {
                                    if widgets::small_button(ui, theme, "Add JSON", true).clicked() {
                                        if let Some(files) = rfd::FileDialog::new()
                                            .add_filter("Geometry JSON", &["json"])
                                            .pick_files()
                                        {
                                            let paths: Vec<String> = files
                                                .into_iter()
                                                .map(|p| p.to_string_lossy().to_string())
                                                .collect();
                                            actions.push(ImportAction::Call {
                                                method: "add_json_paths",
                                                args: json!([paths]),
                                            });
                                        }
                                    }
                                    if widgets::small_button(ui, theme, "Use generated", true)
                                        .clicked()
                                    {
                                        actions.push(ImportAction::Call {
                                            method: "use_generated_outputs",
                                            args: json!([]),
                                        });
                                    }
                                });
                                ui.add_space(6.0);
                                widgets::recessed_frame(theme).show(ui, |ui| {
                                    ui.set_min_height(104.0);
                                    ui.set_width(ui.available_width());
                                    if state.json_files.is_empty() {
                                        ui.label(
                                            RichText::new(
                                                "Drop .json files here or click Add JSON / Use generated.",
                                            )
                                            .small()
                                            .color(theme.text_muted),
                                        );
                                    } else {
                                        let mut select_p: Option<String> = None;
                                        let mut open_prev_p: Option<String> = None;
                                        let mut remove_p: Option<String> = None;
                                        let mut crop_p: Option<String> = None;
                                        egui::ScrollArea::vertical()
                                            .id_salt("imp_queue_scroll")
                                            .max_height(queue_max_h)
                                            .show(ui, |ui| {
                                                for item in &state.json_files {
                                                    let is_sel = state.selected_json.as_deref()
                                                        == Some(item.path.as_str());
                                                    match widgets::queue_row(
                                                        ui,
                                                        theme,
                                                        &item.name,
                                                        &item.path,
                                                        is_sel,
                                                        true,
                                                    ) {
                                                        widgets::QueueRowAction::Select => {
                                                            select_p = Some(item.path.clone());
                                                        }
                                                        widgets::QueueRowAction::DoubleClick => {
                                                            select_p = Some(item.path.clone());
                                                            open_prev_p = Some(item.path.clone());
                                                        }
                                                        widgets::QueueRowAction::Crop => {
                                                            crop_p = Some(item.path.clone());
                                                        }
                                                        widgets::QueueRowAction::Remove => {
                                                            remove_p = Some(item.path.clone());
                                                        }
                                                        widgets::QueueRowAction::None => {}
                                                    }
                                                }
                                            });
                                        if let Some(p) = select_p {
                                            actions.push(ImportAction::SelectJson(p));
                                        }
                                        if let Some(p) = open_prev_p {
                                            actions.push(ImportAction::OpenInGamePreview(p));
                                        }
                                        if let Some(p) = crop_p {
                                            actions.push(ImportAction::OpenCropJson(p));
                                        }
                                        if let Some(p) = remove_p {
                                            actions.push(ImportAction::Call {
                                                method: "remove_json",
                                                args: json!([p]),
                                            });
                                        }
                                    }
                                });
                            });

                            ui.add_space(SHELL_GAP);

                            // Step 4: Advanced Options
                            widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                                widgets::card_header_actions(ui, theme, "Step 4 - Import", |ui| {
                                    let lbl = if state.show_advanced {
                                        "Hide advanced"
                                    } else {
                                        "Show advanced"
                                    };
                                    if widgets::small_button(ui, theme, lbl, true).clicked() {
                                        state.show_advanced = !state.show_advanced;
                                    }
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Click Import JSON once. The app locates the FH6 layer table safely, then writes the design.",
                                    )
                                    .small()
                                    .color(theme.text_muted),
                                );
                                if state.show_advanced {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Manual count address (optional)")
                                            .small()
                                            .color(theme.text_secondary),
                                    );
                                    widgets::styled_text_edit(
                                        ui,
                                        theme,
                                        &mut state.count_address,
                                        "0x... (Auto)",
                                        true,
                                        f32::INFINITY,
                                    );
                                    ui.add_space(5.0);
                                    ui.label(
                                        RichText::new("Manual table address (optional)")
                                            .small()
                                            .color(theme.text_secondary),
                                    );
                                    widgets::styled_text_edit(
                                        ui,
                                        theme,
                                        &mut state.table_address,
                                        "0x... (Auto)",
                                        true,
                                        f32::INFINITY,
                                    );
                                }
                            });
                        });
                });

                ui.add_space(SHELL_GAP);

                // Pinned Sticky Action Dock (aligned to card_outer_w)
                widgets::sticky_dock_frame(theme).show(ui, |ui| {
                    let inner_w = (card_outer_w - 24.0).max(120.0);
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let compact_dock = inner_w < 280.0;
                        let auto_w = if compact_dock { 84.0 } else { 108.0 };
                        let imp_w = (inner_w - auto_w - 8.0).max(76.0);
                        let imp_lbl = if compact_dock { "Import" } else { "Import JSON" };
                        let auto_lbl = if compact_dock { "Locate" } else { "Auto-locate" };
                        let can_import = !state.json_files.is_empty() && has_process;
                        if widgets::primary_button_expanded(
                            ui,
                            theme,
                            imp_lbl,
                            can_import,
                            imp_w,
                        )
                        .clicked()
                        {
                            let parsed_count = state
                                .layer_count
                                .trim()
                                .parse::<u32>()
                                .ok()
                                .filter(|n| *n > 0);
                            if parsed_count.is_none() {
                                state.layer_count_error = true;
                            } else {
                                state.layer_count_error = false;
                                actions.push(ImportAction::Call {
                                    method: "start_import",
                                    args: json!([{
                                        "game": state.selected_game,
                                        "pid_text": selected_pid,
                                        "layer_count": state.layer_count.trim(),
                                        "selected_json": state.selected_json.clone().unwrap_or_default(),
                                        "count_address": state.count_address.trim(),
                                        "table_address": state.table_address.trim(),
                                    }]),
                                });
                            }
                        }
                        if widgets::secondary_button_expanded(
                            ui,
                            theme,
                            auto_lbl,
                            has_process
                                && state
                                    .layer_count
                                    .trim()
                                    .parse::<u32>()
                                    .map(|n| n > 0)
                                    .unwrap_or(false),
                            auto_w,
                        )
                        .clicked()
                        {
                            actions.push(ImportAction::Call {
                                method: "start_auto_locate",
                                args: json!([{
                                    "game": state.selected_game,
                                    "pid_text": selected_pid,
                                    "layer_count": state.layer_count.trim(),
                                }]),
                            });
                        }
                    });
                });
            },
        );
}

fn draw_preview(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut ImportState,
    right_w: f32,
    total_h: f32,
    actions: &mut Vec<ImportAction>,
) {
    // Right column: strictly bounded Preview stage
    widgets::bounded_right_card(ui, theme, Vec2::new(right_w, total_h), |ui, inner_rect| {
        let wide_hdr = inner_rect.width() >= 540.0;
        let has_sel = state.selected_json.is_some();

        let mut draw_action_btns = |ui: &mut Ui, state: &mut ImportState| {
            if widgets::primary_button(ui, theme, "In-Game Preview", has_sel).clicked() {
                if let Some(p) = &state.selected_json {
                    actions.push(ImportAction::OpenInGamePreview(p.clone()));
                }
            }
            if widgets::small_button(ui, theme, "Crop JSON", has_sel).clicked() {
                if let Some(p) = &state.selected_json {
                    actions.push(ImportAction::OpenCropJson(p.clone()));
                }
            }
        };

        if wide_hdr {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Selected JSON Preview")
                        .font(crate::theme::semibold_font(13.0))
                        .color(theme.text_primary),
                );
                if !state.preview_label.is_empty() {
                    widgets::truncated_badge_pill(
                        ui,
                        theme,
                        &state.preview_label,
                        (inner_rect.width() * 0.25).clamp(64.0, 200.0),
                        theme.text_muted,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_action_btns(ui, state);
                    widgets::preview_bg_bar(
                        ui,
                        theme,
                        "imp_preview_bg_picker",
                        &mut state.preview_bg,
                        &mut state.preview_custom_rgb,
                    );
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Selected JSON Preview")
                        .font(crate::theme::semibold_font(13.0))
                        .color(theme.text_primary),
                );
                if !state.preview_label.is_empty() {
                    widgets::truncated_badge_pill(
                        ui,
                        theme,
                        &state.preview_label,
                        (inner_rect.width() - 160.0).max(64.0),
                        theme.text_muted,
                    );
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().item_spacing.y = 4.0;
                widgets::preview_bg_bar(
                    ui,
                    theme,
                    "imp_preview_bg_picker",
                    &mut state.preview_bg,
                    &mut state.preview_custom_rgb,
                );
                draw_action_btns(ui, state);
            });
        }
        ui.add_space(6.0);
            let stage_h = (inner_rect.bottom() - ui.cursor().top()).max(80.0);
            let stage_size = Vec2::new(inner_rect.width(), stage_h);
            let (stage_rect, stage_resp) = ui.allocate_exact_size(stage_size, Sense::click());
            let stage_cr = CornerRadius::same(12);
            let painter = ui.painter().with_clip_rect(stage_rect);
            match state.preview_bg {
                widgets::PreviewBgMode::Checker => {
                    painter.rect_filled(stage_rect, stage_cr, theme.stage_bg);
                    crate::image_util::draw_checkerboard(&painter, stage_rect.shrink(1.0), 14.0);
                }
                widgets::PreviewBgMode::Color(col) => {
                    painter.rect_filled(stage_rect, stage_cr, col);
                }
            }
            painter.rect_stroke(
                stage_rect,
                stage_cr,
                theme.border_stroke(),
                StrokeKind::Inside,
            );

            if state.selected_json.is_some() && stage_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if stage_resp.clicked()
                && state.selected_json.is_some()
            {
                if let Some(p) = &state.selected_json {
                    actions.push(ImportAction::OpenInGamePreview(p.clone()));
                }
            }

            if let Some(vinyl) = &state.preview_vinyl {
                let cw = vinyl.width.max(1) as f32;
                let ch = vinyl.height.max(1) as f32;
                let max_w = (stage_rect.width() - 24.0).max(10.0);
                let max_h = (stage_rect.height() - 24.0).max(10.0);
                let scale = (max_w / cw).min(max_h / ch);
                let draw_size = Vec2::new(cw * scale, ch * scale);
                let origin = egui::Rect::from_center_size(stage_rect.center(), draw_size).min;
                crate::json_renderer::paint_vinyl_vector(
                    &painter,
                    vinyl,
                    vinyl.shapes.len(),
                    origin,
                    scale,
                );
            } else if let Some(tex) = &state.preview_texture {
                let img_size = tex.size_vec2();
                let max_w = (stage_rect.width() - 24.0).max(10.0);
                let max_h = (stage_rect.height() - 24.0).max(10.0);
                let scale = (max_w / img_size.x.max(1.0)).min(max_h / img_size.y.max(1.0));
                let img_rect = crate::image_util::snap_rect_to_pixels(
                    egui::Rect::from_center_size(stage_rect.center(), img_size * scale),
                    ui.ctx().pixels_per_point(),
                );
                painter.image(
                    tex.id(),
                    img_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                let msg = if state.selected_json.is_some() {
                    "Rendering JSON preview..."
                } else {
                    "Select a JSON file to preview it here."
                };
                painter.text(
                    stage_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    msg,
                    egui::FontId::proportional(13.0),
                    theme.text_muted,
                );
            }
            if state.selected_json.is_some() {
                let exp_rect = egui::Rect::from_min_size(
                    egui::pos2(stage_rect.right() - 38.0, stage_rect.top() + 10.0),
                    Vec2::splat(28.0),
                );
                let mut clicked_exp = false;
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(exp_rect), |ui| {
                    clicked_exp =
                        widgets::expand_icon_button(ui, theme, false, "Fullscreen Preview (F)")
                            .clicked();
                });
                if clicked_exp {
                    if let Some(p) = &state.selected_json {
                        actions.push(ImportAction::OpenInGamePreview(p.clone()));
                    }
                }
            }
        });
}
