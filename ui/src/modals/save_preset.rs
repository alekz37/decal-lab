use crate::theme::Theme;
use crate::widgets;
use egui::{Align2, RichText, Ui};

#[derive(Default)]
pub struct SavePresetModal {
    pub open: bool,
    pub filename: String,
}

pub enum SavePresetResult {
    None,
    Save(String),
}

pub fn draw(ctx: &egui::Context, theme: &Theme, state: &mut SavePresetModal) -> SavePresetResult {
    if !state.open {
        return SavePresetResult::None;
    }
    let mut result = SavePresetResult::None;
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::new("save_preset_backdrop"))
        .fixed_pos(egui::Pos2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            ui.painter().rect_filled(
                screen,
                0.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 160),
            );
            ui.allocate_rect(screen, egui::Sense::click());
        });

    let screen = ctx.screen_rect();
    let max_w = (screen.width() - 48.0).max(240.0);
    let max_h = (screen.height() - 48.0).max(120.0);
    let win_size = egui::vec2(380.0_f32.min(max_w), 150.0_f32.min(max_h));

    egui::Window::new("Save Custom Preset")
        .id(egui::Id::new("save_preset_win"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .frame(widgets::modal_frame(theme))
        .fixed_size(win_size)
        .show(ctx, |ui: &mut Ui| {
            widgets::card_header(ui, theme, "Save Custom Preset", |ui| {
                if widgets::close_icon_button(ui, theme, 26.0).clicked() {
                    close = true;
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new("Preset file name (saved under config/settings/):")
                    .small()
                    .color(theme.text_secondary),
            );
            ui.add_space(4.0);
            let name_err = validate_preset_name(&state.filename);
            let resp = widgets::styled_text_edit(
                ui,
                theme,
                &mut state.filename,
                "my-custom-preset",
                false,
                f32::INFINITY,
            );
            if let Some(err) = name_err.as_ref().filter(|_| !state.filename.trim().is_empty()) {
                ui.label(RichText::new(*err).small().color(theme.coral));
            }
            let enter = resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let valid = name_err.is_none();
                if (widgets::primary_button(ui, theme, "Save Preset", valid).clicked() || (enter && valid)) && valid {
                    result = SavePresetResult::Save(state.filename.trim().to_string());
                    close = true;
                }
                if widgets::secondary_button(ui, theme, "Cancel", true).clicked() {
                    close = true;
                }
            });
        });

    if close {
        state.open = false;
        state.filename.clear();
    }
    result
}

fn validate_preset_name(raw: &str) -> Option<&'static str> {
    let name = raw.trim();
    if name.is_empty() {
        return Some("Enter a name.");
    }
    if name.starts_with('_') {
        return Some("Names starting with '_' are hidden.");
    }
    if name.ends_with('.') || raw.ends_with(' ') && name != raw {
        return Some("Name cannot end with a dot or space.");
    }
    if name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()) {
        return Some("Name contains characters not allowed in file names.");
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"];
    let is_com_lpt = (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.len() == 4
        && stem.chars().last().is_some_and(|c| c.is_ascii_digit() && c != '0');
    if reserved.contains(&stem.as_str()) || is_com_lpt {
        return Some("That name is reserved by Windows.");
    }
    None
}
