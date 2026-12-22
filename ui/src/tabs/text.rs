use crate::theme::{Theme, SHELL_GAP, SPLIT_GAP};
use crate::widgets;
use egui::{RichText, TextureHandle, Ui};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct FontEntry {
    pub label: String,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct TextPresetEntry {
    pub id: String,
    pub label: String,
}

pub struct TextState {
    pub bootstrapped: bool,
    pub text: String,
    pub scripts: Vec<(String, String)>, // (key, label)
    pub selected_script_idx: usize,
    pub fonts: Vec<FontEntry>,
    pub selected_font_idx: usize,
    pub custom_font_path: String,
    pub presets: Vec<TextPresetEntry>,
    pub selected_preset_idx: usize,
    pub shape_mode: String,
    pub trace_method: String,
    pub color: [u8; 4],
    pub estimated_layers: Option<u64>,
    pub coverage_info: String,
    pub coverage_ok: bool,
    pub preview_texture: Option<TextureHandle>,
    pub last_output_json: String,
    pub generating: bool,
}

impl Default for TextState {
    fn default() -> Self {
        Self {
            bootstrapped: false,
            text: "FORZA FH6".to_string(),
            scripts: vec![
                ("universal".to_string(), "Universal".to_string()),
                ("japanese".to_string(), "Japanese (Kana/Kanji)".to_string()),
                ("chinese".to_string(), "Chinese (Hanzi)".to_string()),
                ("korean".to_string(), "Korean (Hangul)".to_string()),
            ],
            selected_script_idx: 0,
            fonts: Vec::new(),
            selected_font_idx: 0,
            custom_font_path: String::new(),
            presets: Vec::new(),
            selected_preset_idx: 0,
            shape_mode: String::new(),
            trace_method: "auto".to_string(),
            color: [255, 255, 255, 255],
            estimated_layers: None,
            coverage_info: String::new(),
            coverage_ok: true,
            preview_texture: None,
            last_output_json: String::new(),
            generating: false,
        }
    }
}

impl TextState {
    pub fn current_script(&self) -> &str {
        self.scripts
            .get(self.selected_script_idx)
            .map(|(k, _)| k.as_str())
            .unwrap_or("universal")
    }

    pub fn current_font_path(&self) -> String {
        if !self.custom_font_path.is_empty() {
            return self.custom_font_path.clone();
        }
        self.fonts
            .get(self.selected_font_idx)
            .map(|f| f.path.clone())
            .unwrap_or_default()
    }

    pub fn apply_bootstrap(&mut self, val: &Value) {
        self.bootstrapped = true;
        if let Some(arr) = val.get("scripts").and_then(Value::as_array) {
            let parsed: Vec<(String, String)> = arr
                .iter()
                .filter_map(|item| {
                    if let Some(s) = item.as_str() {
                        Some((s.to_string(), s.to_string()))
                    } else {
                        let k = item.get("key").or_else(|| item.get("id"))?.as_str()?;
                        let l = item
                            .get("label")
                            .or_else(|| item.get("name"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| script_label(k));
                        Some((k.to_string(), l))
                    }
                })
                .collect();
            if !parsed.is_empty() {
                self.scripts = parsed;
                if self.selected_script_idx >= self.scripts.len() {
                    self.selected_script_idx = 0;
                }
            }
        }
        if let Some(arr) = val.get("presets").and_then(Value::as_array) {
            self.presets = arr
                .iter()
                .filter_map(|p| {
                    let id = p.get("id").or_else(|| p.get("key"))?.as_str()?.to_string();
                    let label = p
                        .get("label")
                        .or_else(|| p.get("name"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| humanize_id(&id));
                    Some(TextPresetEntry { id, label })
                })
                .collect();
            if self.selected_preset_idx >= self.presets.len() {
                self.selected_preset_idx = 0;
            }
        }
        if let Some(arr) = val.get("fonts").and_then(Value::as_array) {
            self.apply_fonts_array(arr);
        } else if let Some(arr) = val
            .get("fonts_by_script")
            .and_then(|m| m.get(self.current_script()))
            .and_then(Value::as_array)
        {
            self.apply_fonts_array(arr);
        }
    }

    pub fn apply_fonts_array(&mut self, arr: &[Value]) {
        self.fonts = arr
            .iter()
            .filter_map(|f| {
                let path = f.get("path")?.as_str()?.to_string();
                let label = f
                    .get("label")
                    .or_else(|| f.get("name"))
                    .or_else(|| f.get("family"))
                    .and_then(Value::as_str)
                    .unwrap_or(&path)
                    .to_string();
                Some(FontEntry { label, path })
            })
            .collect();
        if self.selected_font_idx >= self.fonts.len() {
            self.selected_font_idx = 0;
        }
    }
}

fn script_label(id: &str) -> String {
    match id {
        "universal" => "Universal",
        "japanese" => "Japanese (Kana/Kanji)",
        "chinese" => "Chinese (Hanzi)",
        "korean" => "Korean (Hangul)",
        other => return humanize_id(other),
    }
    .to_string()
}

fn humanize_id(id: &str) -> String {
    let s = id.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub enum TextAction {
    Call { method: &'static str, args: Value },
    SendToImport(String),
}

pub fn draw(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut TextState,
    actions: &mut Vec<TextAction>,
) {
    if !state.bootstrapped {
        state.bootstrapped = true;
        actions.push(TextAction::Call {
            method: "text_get_bootstrap",
            args: json!([]),
        });
    }

    let total_w = ui.available_width();
    let total_h = ui.available_height().max(220.0);

    match widgets::compute_split_layout(total_w, total_h, 300.0, 180.0) {
        widgets::SplitLayout::SideBySide { left_w, right_w } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SPLIT_GAP;
                draw_controls(ui, theme, state, left_w, total_h, actions);
                draw_preview(ui, theme, state, right_w, total_h);
            });
        }
        widgets::SplitLayout::Stacked {
            width,
            preview_h,
            controls_h,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPLIT_GAP;
                draw_preview(ui, theme, state, width, preview_h);
                draw_controls(ui, theme, state, width, controls_h, actions);
            });
        }
    }
}

fn draw_controls(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut TextState,
    left_w: f32,
    total_h: f32,
    actions: &mut Vec<TextAction>,
) {
    let card_outer_w = (left_w - 10.0).max(120.0);

    // Left column
    ui.allocate_ui_with_layout(
        egui::vec2(left_w, total_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_max_width(left_w);
            egui::ScrollArea::vertical()
                .id_salt("text_left")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                        widgets::card_header_actions(ui, theme, "Text Vinyl (Unicode / CJK / RTL)", |ui| {
                                if widgets::small_button(ui, theme, "Random sample", true).clicked() {
                                    actions.push(TextAction::Call {
                                        method: "text_random_benchmark",
                                        args: json!([state.current_script()]),
                                    });
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Input text (native Windows IME supported for Japanese / Chinese / Korean / RTL)")
                                    .small()
                                    .color(theme.text_muted),
                            );
                            ui.add(
                                egui::TextEdit::multiline(&mut state.text)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Script").small().color(theme.text_secondary));
                                let prev = state.selected_script_idx;
                                let sel_lbl = state
                                    .scripts
                                    .get(state.selected_script_idx)
                                    .map(|(_, l)| l.as_str())
                                    .unwrap_or("Universal");
                                let script_w = (ui.available_width() - 96.0).clamp(96.0, 200.0);
                                egui::ComboBox::from_id_salt("txt_script")
                                    .selected_text(sel_lbl)
                                    .width(script_w)
                                    .show_ui(ui, |ui| {
                                        widgets::compact_popup_spacing(ui);
                                        for (i, (_, label)) in state.scripts.iter().enumerate() {
                                            ui.selectable_value(&mut state.selected_script_idx, i, label);
                                        }
                                    });
                                if state.selected_script_idx != prev {
                                    actions.push(TextAction::Call {
                                        method: "text_discover_fonts",
                                        args: json!([state.current_script(), false]),
                                    });
                                }
                                if widgets::small_button(ui, theme, "Scan Fonts", true).clicked() {
                                    actions.push(TextAction::Call {
                                        method: "text_discover_fonts",
                                        args: json!([state.current_script(), true]),
                                    });
                                }
                            });
                        });

                        ui.add_space(SHELL_GAP);

                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header_actions(ui, theme, "Font & Style", |ui| {
                                if widgets::small_button(ui, theme, "Browse font...", true).clicked() {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .add_filter("Fonts", &["ttf", "otf", "ttc"])
                                        .pick_file()
                                    {
                                        state.custom_font_path = p.to_string_lossy().to_string();
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            if !state.fonts.is_empty() {
                                let sel_lbl = state
                                    .fonts
                                    .get(state.selected_font_idx)
                                    .map(|f| f.label.as_str())
                                    .unwrap_or("Select font");
                                egui::ComboBox::from_id_salt("txt_font")
                                    .selected_text(sel_lbl)
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        widgets::compact_popup_spacing(ui);
                                        for (i, f) in state.fonts.iter().enumerate() {
                                            if ui.selectable_value(&mut state.selected_font_idx, i, &f.label).clicked() {
                                                state.custom_font_path.clear();
                                            }
                                        }
                                    });
                            }
                            if !state.custom_font_path.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("Custom: {}", state.custom_font_path))
                                                .small()
                                                .color(theme.accent),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&state.custom_font_path);
                                    if widgets::small_button(ui, theme, "×", true).clicked() {
                                        state.custom_font_path.clear();
                                    }
                                });
                            }
                            if !state.presets.is_empty() {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Preset").small().color(theme.text_secondary));
                                    let p_lbl = state
                                        .presets
                                        .get(state.selected_preset_idx)
                                        .map(|p| p.label.as_str())
                                        .unwrap_or("Default");
                                    egui::ComboBox::from_id_salt("txt_preset")
                                        .selected_text(p_lbl)
                                        .show_ui(ui, |ui| {
                                            widgets::compact_popup_spacing(ui);
                                            for (i, p) in state.presets.iter().enumerate() {
                                                ui.selectable_value(&mut state.selected_preset_idx, i, &p.label);
                                            }
                                        });
                                    widgets::preset_info_badge(ui, theme, p_lbl);
                                });
                            }
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Color").small().color(theme.text_secondary));
                                ui.color_edit_button_srgba_unmultiplied(&mut state.color);
                                ui.label(RichText::new("Shape").small().color(theme.text_secondary));
                                egui::ComboBox::from_id_salt("txt_shape_mode")
                                    .selected_text(if state.shape_mode.is_empty() {
                                        "preset"
                                    } else {
                                        state.shape_mode.as_str()
                                    })
                                    .width(90.0)
                                    .show_ui(ui, |ui| {
                                        widgets::compact_popup_spacing(ui);
                                        for m in ["", "rectangles", "ellipses", "circles"] {
                                            let lbl = if m.is_empty() { "preset" } else { m };
                                            ui.selectable_value(&mut state.shape_mode, m.to_string(), lbl);
                                        }
                                    });
                            });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if widgets::secondary_button(ui, theme, "Check Coverage", !state.text.trim().is_empty()).clicked() {
                                    actions.push(TextAction::Call {
                                        method: "text_check_coverage",
                                        args: json!([state.text, state.current_font_path(), state.current_script()]),
                                    });
                                }
                                if widgets::secondary_button(ui, theme, "Preview Font", !state.text.trim().is_empty()).clicked() {
                                    actions.push(TextAction::Call {
                                        method: "text_render_font_preview",
                                        args: json!([
                                            state.text,
                                            state.current_font_path(),
                                            48,
                                            state.color,
                                            state.current_script()
                                        ]),
                                    });
                                }
                                if widgets::secondary_button(ui, theme, "Estimate Layers", !state.text.trim().is_empty()).clicked() {
                                    let preset_id = state
                                        .presets
                                        .get(state.selected_preset_idx)
                                        .map(|p| p.id.clone())
                                        .unwrap_or_default();
                                    actions.push(TextAction::Call {
                                        method: "text_estimate_layers",
                                        args: json!([{
                                            "text": state.text,
                                            "font_path": state.current_font_path(),
                                            "script": state.current_script(),
                                            "preset": preset_id,
                                            "shape_mode": state.shape_mode,
                                            "trace_method": state.trace_method,
                                        }]),
                                    });
                                }
                            });
                            if !state.coverage_info.is_empty() {
                                ui.add_space(4.0);
                                ui.label(RichText::new(&state.coverage_info).small().color(
                                    if state.coverage_ok { theme.emerald } else { theme.coral },
                                ));
                            }
                            if let Some(est) = state.estimated_layers {
                                ui.label(
                                    RichText::new(format!("Estimated layers: {est}"))
                                        .small()
                                        .monospace()
                                        .color(theme.amber),
                                );
                            }
                        });

                        ui.add_space(SHELL_GAP);

                        ui.horizontal_wrapped(|ui| {
                            let can_gen = !state.generating && !state.text.trim().is_empty();
                            if widgets::primary_button(ui, theme, "Generate Text JSON", can_gen).clicked() {
                                state.generating = true;
                                let preset_id = state
                                    .presets
                                    .get(state.selected_preset_idx)
                                    .map(|p| p.id.clone())
                                    .unwrap_or_default();
                                actions.push(TextAction::Call {
                                    method: "text_generate_typed",
                                    args: json!([{
                                        "text": state.text,
                                        "font_path": state.current_font_path(),
                                        "script": state.current_script(),
                                        "preset": preset_id,
                                        "shape_mode": state.shape_mode,
                                        "trace_method": state.trace_method,
                                        "color": state.color,
                                    }]),
                                });
                            }
                            if !state.last_output_json.is_empty()
                                && widgets::secondary_button(ui, theme, "Send to Import", true).clicked()
                            {
                                actions.push(TextAction::SendToImport(state.last_output_json.clone()));
                            }
                            if widgets::small_button(ui, theme, "Open Folder", true).clicked() {
                                actions.push(TextAction::Call {
                                    method: "text_open_output_folder",
                                    args: json!([]),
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
    state: &TextState,
    right_w: f32,
    total_h: f32,
) {
    // Right column: strictly bounded Preview
    widgets::bounded_right_card(
            ui,
            theme,
            egui::vec2(right_w, total_h),
            |ui, inner_rect| {
                widgets::card_header(ui, theme, "Font & Vinyl Preview", |_| {});
                ui.add_space(6.0);
                let stage_h = (inner_rect.bottom() - ui.cursor().top()).max(80.0);
                let (stage_rect, _) = ui.allocate_exact_size(
                    egui::vec2(inner_rect.width(), stage_h),
                    egui::Sense::hover(),
                );
                let cr = egui::CornerRadius::same(12);
                let painter = ui.painter().with_clip_rect(stage_rect);
                painter.rect_filled(stage_rect, cr, theme.stage_bg);
                crate::image_util::draw_checkerboard(&painter, stage_rect.shrink(1.0), 14.0);
                painter.rect_stroke(stage_rect, cr, theme.border_stroke(), egui::StrokeKind::Inside);
                if let Some(tex) = &state.preview_texture {
                    let s = tex.size_vec2();
                    let max_w = (stage_rect.width() - 24.0).max(10.0);
                    let max_h = (stage_rect.height() - 24.0).max(10.0);
                    let scale = (max_w / s.x.max(1.0)).min(max_h / s.y.max(1.0)).max(0.05);
                    let img_rect = egui::Rect::from_center_size(stage_rect.center(), s * scale);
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
                        "Click 'Preview Font' to render glyph preview.",
                        egui::FontId::proportional(13.0),
                        theme.text_muted,
                    );
                }
            },
        );
}
