use crate::theme::Theme;
use crate::widgets;
use egui::{Align2, RichText, Ui};
use serde_json::Value;

#[derive(Default)]
pub struct UpdateModal {
    pub open: bool,
    pub status: String,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub notes: String,
    pub has_update: bool,
    pub busy: bool,
    pub can_auto_install: bool,
    pub progress_pct: f32,
}

impl UpdateModal {
    pub fn apply_state(&mut self, val: &Value) {
        let s = |k: &str| val.get(k).and_then(Value::as_str);
        if let Some(v) = s("current").or_else(|| s("current_version")) {
            self.current_version = v.to_string();
        }
        if let Some(v) = s("latest").or_else(|| s("latest_version")) {
            self.latest_version = v.to_string();
        }
        if let Some(v) = s("release_url") {
            self.release_url = v.to_string();
        }
        if let Some(v) = s("changelog").or_else(|| s("notes")) {
            self.notes = v.to_string();
        }
        let status = s("status").unwrap_or("");
        let error = s("error").filter(|e| !e.is_empty());
        self.status = match (error, status) {
            (Some(e), _) => format!("Error: {e}"),
            (None, "") => s("message").unwrap_or("").to_string(),
            (None, "available") => "Update available".to_string(),
            (None, "up_to_date") => "You are up to date".to_string(),
            (None, other) => {
                let mut c = other.replace('_', " ");
                if let Some(f) = c.get(0..1) {
                    c = f.to_uppercase() + &c[1..];
                }
                c
            }
        };
        self.can_auto_install = val
            .get("can_auto_install")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if val.get("status").is_some() {
            self.has_update = status == "available"
                || val
                    .get("update_available")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            self.busy = matches!(
                status,
                "checking" | "downloading" | "verifying" | "extracting" | "installing" | "staging" | "restarting"
            );
        } else {
            self.has_update = val
                .get("update_available")
                .and_then(Value::as_bool)
                .unwrap_or(self.has_update);
            self.busy = val.get("busy").and_then(Value::as_bool).unwrap_or(false);
        }
        if let Some(p) = val.get("percent").or_else(|| val.get("progress")).and_then(Value::as_f64) {
            self.progress_pct = (p as f32).clamp(0.0, 100.0);
        }
    }
}

pub enum UpdateAction {
    None,
    Recheck,
    Install,
    OpenRelease(String),
}

pub fn draw(ctx: &egui::Context, theme: &Theme, state: &mut UpdateModal) -> UpdateAction {
    if !state.open {
        return UpdateAction::None;
    }
    let mut action = UpdateAction::None;
    let mut close = !state.busy && ctx.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::new("update_modal_backdrop"))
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

    egui::Window::new("Updates")
        .id(egui::Id::new("update_modal_win"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .frame(widgets::modal_frame(theme))
        .default_width(440.0)
        .show(ctx, |ui: &mut Ui| {
            ui.set_width(440.0);
            widgets::card_header(ui, theme, "Software Updates", |ui| {
                if widgets::close_icon_button(ui, theme, 26.0).clicked() && !state.busy {
                    close = true;
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Current: {}", state.current_version)).monospace().small());
                if !state.latest_version.is_empty() {
                    ui.label(RichText::new(format!("Latest: {}", state.latest_version)).monospace().small().color(
                        if state.has_update { theme.amber } else { theme.emerald }
                    ));
                }
            });
            if !state.status.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&state.status).color(theme.text_secondary).small());
            }
            if state.busy {
                ui.add_space(6.0);
                widgets::progress_bar(ui, theme, state.progress_pct, ui.available_width(), 8.0);
            }
            if !state.notes.is_empty() {
                ui.add_space(8.0);
                widgets::recessed_frame(theme).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(100.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new(&state.notes).small().color(theme.text_secondary));
                        });
                });
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if state.has_update
                    && state.can_auto_install
                    && widgets::primary_button(ui, theme, "Install Update", !state.busy).clicked()
                {
                    action = UpdateAction::Install;
                }
                if widgets::secondary_button(ui, theme, "Check Again", !state.busy).clicked() {
                    action = UpdateAction::Recheck;
                }
                if !state.release_url.is_empty()
                    && widgets::small_button(ui, theme, "Release Page", true).clicked()
                {
                    action = UpdateAction::OpenRelease(state.release_url.clone());
                }
            });
        });

    if close {
        state.open = false;
    }
    action
}
