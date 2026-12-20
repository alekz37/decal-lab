use crate::theme::Theme;
use crate::widgets;
use egui::{RichText, Ui};
use serde_json::{json, Value};

pub struct ExportState {
    pub layer_count: String,
    pub last_exported_path: String,
    pub last_shape_count: Option<u64>,
    pub exporting: bool,
    pub notes: String,
    pub preview_texture: Option<egui::TextureHandle>,
    pub preview_bg: widgets::PreviewBgMode,
    pub preview_custom_rgb: [u8; 3],
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            layer_count: String::new(),
            last_exported_path: String::new(),
            last_shape_count: None,
            exporting: false,
            notes: "Select the active Forza Horizon 6 process and enter the exact layer count shown in-game to export the full vinyl group with all shape parameters.".to_string(),
            preview_texture: None,
            preview_bg: widgets::PreviewBgMode::Checker,
            preview_custom_rgb: [0x24, 0x63, 0xeb],
        }
    }
}

pub enum ExportAction {
    Call { method: &'static str, args: Value },
    AddToImport(String),
    OpenInGamePreview(String),
}

pub fn draw(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut ExportState,
    selected_pid: &str,
    has_process: bool,
    actions: &mut Vec<ExportAction>,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height().max(220.0);

    match widgets::compute_split_layout(total_w, total_h, 300.0, 180.0) {
        widgets::SplitLayout::SideBySide { left_w, right_w } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::SPLIT_GAP;
                draw_controls(ui, theme, state, selected_pid, has_process, left_w, total_h, actions);
                draw_preview(ui, theme, state, right_w, total_h, actions);
            });
        }
        widgets::SplitLayout::Stacked {
            width,
            preview_h,
            controls_h,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = crate::theme::SPLIT_GAP;
                draw_preview(ui, theme, state, width, preview_h, actions);
                draw_controls(ui, theme, state, selected_pid, has_process, width, controls_h, actions);
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_controls(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut ExportState,
    selected_pid: &str,
    has_process: bool,
    left_w: f32,
    total_h: f32,
    actions: &mut Vec<ExportAction>,
) {
    let card_outer_w = (left_w - 10.0).max(120.0);

    // Left column (scrollable on compact windows)
    ui.allocate_ui_with_layout(
        egui::vec2(left_w, total_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_max_width(left_w);
            egui::ScrollArea::vertical()
                .id_salt("exp_left_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                        widgets::card_header_actions(ui, theme, "Export Full-Shape Vinyl Group", |ui| {
                                if widgets::small_button(ui, theme, "Refresh PID", true).clicked() {
                                    actions.push(ExportAction::Call {
                                        method: "refresh_processes",
                                        args: json!([]),
                                    });
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(if has_process {
                                    format!("Active game: {selected_pid}")
                                } else {
                                    "No Forza Horizon 6 process detected.".to_string()
                                })
                                .color(if has_process {
                                    theme.emerald
                                } else {
                                    theme.text_muted
                                })
                                .small(),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("In-game layer count")
                                    .color(theme.text_secondary)
                                    .small(),
                            );
                            widgets::styled_text_edit(
                                ui,
                                theme,
                                &mut state.layer_count,
                                "e.g. 1200",
                                true,
                                f32::INFINITY,
                            );
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                let can_export = !state.exporting
                                    && has_process
                                    && state
                                        .layer_count
                                        .trim()
                                        .parse::<u32>()
                                        .map(|n| n > 0)
                                        .unwrap_or(false);
                                if widgets::primary_button(
                                    ui,
                                    theme,
                                    "Start Full-Shape Export",
                                    can_export,
                                )
                                .clicked()
                                {
                                    let mut payload = json!({
                                        "layer_count": state.layer_count.trim(),
                                        "pid_text": selected_pid,
                                    });
                                    if let Some(save_path) = rfd::FileDialog::new()
                                        .set_file_name(format!(
                                            "fh6-export-{}.json",
                                            state.layer_count.trim()
                                        ))
                                        .add_filter("JSON", &["json"])
                                        .save_file()
                                    {
                                        payload["output_path"] =
                                            json!(save_path.to_string_lossy().to_string());
                                        state.exporting = true;
                                        actions.push(ExportAction::Call {
                                            method: "start_full_shape_export",
                                            args: json!([payload]),
                                        });
                                    }
                                }
                            });
                        });

                        ui.add_space(crate::theme::SHELL_GAP);

                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header(ui, theme, "Result & Diagnostics", |_| {});
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(&state.notes)
                                    .color(theme.text_secondary)
                                    .small(),
                            );
                            if !state.last_exported_path.is_empty() {
                                ui.add_space(6.0);
                                widgets::recessed_frame(theme).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&state.last_exported_path)
                                                .monospace()
                                                .size(11.0)
                                                .color(theme.text_primary),
                                        )
                                        .wrap(),
                                    );
                                    if let Some(cnt) = state.last_shape_count {
                                        ui.label(
                                            RichText::new(format!("{cnt} shapes exported"))
                                                .small()
                                                .color(theme.emerald),
                                        );
                                    }
                                });
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if widgets::secondary_button(
                                        ui,
                                        theme,
                                        "Send to Import",
                                        true,
                                    )
                                    .clicked()
                                    {
                                        actions.push(ExportAction::AddToImport(
                                            state.last_exported_path.clone(),
                                        ));
                                    }
                                    if widgets::secondary_button(
                                        ui,
                                        theme,
                                        "In-Game Preview",
                                        true,
                                    )
                                    .clicked()
                                    {
                                        actions.push(ExportAction::OpenInGamePreview(
                                            state.last_exported_path.clone(),
                                        ));
                                    }
                                });
                            }
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if widgets::small_button(ui, theme, "Open Folder", true).clicked() {
                                    actions.push(ExportAction::Call {
                                        method: "open_full_shape_folder",
                                        args: json!([]),
                                    });
                                }
                                if widgets::small_button(ui, theme, "Export Report", true).clicked()
                                {
                                    if let Some(save_path) = rfd::FileDialog::new()
                                        .add_filter("ZIP archive", &["zip"])
                                        .set_file_name("forza-painter-fh6-full-shape-report.zip")
                                        .save_file()
                                    {
                                        actions.push(ExportAction::Call {
                                            method: "export_full_shape_report",
                                            args: json!([save_path.to_string_lossy().to_string()]),
                                        });
                                    }
                                }
                            });
                        });
                    });
            },
        );
}

fn draw_preview(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut ExportState,
    right_w: f32,
    total_h: f32,
    actions: &mut Vec<ExportAction>,
) {
    // Right column: strictly bounded Preview stage
    widgets::bounded_right_card(
        ui,
        theme,
        egui::vec2(right_w, total_h),
        |ui, inner_rect| {
            let wide_hdr = inner_rect.width() >= 560.0;
            let has_exp = !state.last_exported_path.is_empty();

            let mut draw_action_btns = |ui: &mut Ui| {
                if widgets::primary_button(ui, theme, "In-Game Preview", has_exp).clicked() {
                    actions.push(ExportAction::OpenInGamePreview(
                        state.last_exported_path.clone(),
                    ));
                }
                if widgets::small_button(ui, theme, "Continue to Import", has_exp).clicked() {
                    actions.push(ExportAction::AddToImport(
                        state.last_exported_path.clone(),
                    ));
                }
            };

            if wide_hdr {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Exported Preview")
                            .font(crate::theme::semibold_font(13.0))
                            .color(theme.text_primary),
                    );
                    if has_exp {
                        let base = std::path::Path::new(&state.last_exported_path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&state.last_exported_path);
                        widgets::truncated_badge_pill(
                            ui,
                            theme,
                            base,
                            (inner_rect.width() * 0.25).clamp(70.0, 180.0),
                            theme.text_muted,
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_action_btns(ui);
                        widgets::preview_bg_bar(
                            ui,
                            theme,
                            "exp_preview_bg_picker",
                            &mut state.preview_bg,
                            &mut state.preview_custom_rgb,
                        );
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Exported Preview")
                            .font(crate::theme::semibold_font(13.0))
                            .color(theme.text_primary),
                    );
                    if has_exp {
                        let base = std::path::Path::new(&state.last_exported_path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&state.last_exported_path);
                        widgets::truncated_badge_pill(
                            ui,
                            theme,
                            base,
                            (inner_rect.width() - 130.0).max(64.0),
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
                        "exp_preview_bg_picker",
                        &mut state.preview_bg,
                        &mut state.preview_custom_rgb,
                    );
                    draw_action_btns(ui);
                });
            }
                ui.add_space(6.0);
                let stage_h = (inner_rect.bottom() - ui.cursor().top()).max(80.0);
                let (stage_rect, stage_resp) = ui.allocate_exact_size(
                    egui::vec2(inner_rect.width(), stage_h),
                    egui::Sense::click(),
                );
                let cr = egui::CornerRadius::same(12);
                let painter = ui.painter().with_clip_rect(stage_rect);
                match state.preview_bg {
                    widgets::PreviewBgMode::Checker => {
                        painter.rect_filled(stage_rect, cr, theme.stage_bg);
                        crate::image_util::draw_checkerboard(&painter, stage_rect.shrink(1.0), 14.0);
                    }
                    widgets::PreviewBgMode::Color(col) => {
                        painter.rect_filled(stage_rect, cr, col);
                    }
                }
                painter.rect_stroke(stage_rect, cr, theme.border_stroke(), egui::StrokeKind::Inside);
                if !state.last_exported_path.is_empty() && stage_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if stage_resp.clicked()
                    && !state.last_exported_path.is_empty()
                {
                    actions.push(ExportAction::OpenInGamePreview(
                        state.last_exported_path.clone(),
                    ));
                }
                if let Some(tex) = &state.preview_texture {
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
                    painter.text(
                        stage_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "No exported vinyl preview yet.",
                        egui::FontId::proportional(13.0),
                        theme.text_muted,
                    );
                }
                if !state.last_exported_path.is_empty() {
                    let exp_rect = egui::Rect::from_min_size(
                        egui::pos2(stage_rect.right() - 38.0, stage_rect.top() + 10.0),
                        egui::Vec2::splat(28.0),
                    );
                    let mut clicked_exp = false;
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(exp_rect), |ui| {
                        clicked_exp =
                            widgets::expand_icon_button(ui, theme, false, "Fullscreen Preview (F)")
                                .clicked();
                    });
                    if clicked_exp {
                        actions.push(ExportAction::OpenInGamePreview(
                            state.last_exported_path.clone(),
                        ));
                    }
                }
            },
        );
}
