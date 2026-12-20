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

    let screen = ctx.screen_rect();
    let win_w = (screen.width() - 48.0).clamp(260.0, 560.0);
    let notes_max_h = (screen.height() * 0.42).clamp(110.0, 340.0);
    egui::Window::new("Updates")
        .id(egui::Id::new("update_modal_win"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .frame(widgets::modal_frame(theme))
        .default_width(win_w)
        .show(ctx, |ui: &mut Ui| {
            ui.set_width(win_w);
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
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("update_notes_scroll")
                        .max_height(notes_max_h)
                        .show(ui, |ui| {
                            render_markdown(ui, theme, &state.notes);
                        });
                });
            }
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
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

#[derive(Debug, PartialEq, Eq)]
enum MdSpan<'a> {
    Text(&'a str),
    Bold(&'a str),
    Italic(&'a str),
    Code(&'a str),
    Link { label: &'a str, url: &'a str },
}

fn parse_inline_markdown(mut s: &str) -> Vec<MdSpan<'_>> {
    let mut out = Vec::new();
    while !s.is_empty() {
        // Find the earliest marker character.
        let next_pos = s.find(|c| matches!(c, '*' | '_' | '`' | '['));
        let Some(pos) = next_pos else {
            out.push(MdSpan::Text(s));
            break;
        };
        if pos > 0 {
            out.push(MdSpan::Text(&s[..pos]));
            s = &s[pos..];
        }
        // Inline code: `...`
        if let Some(rest) = s.strip_prefix('`') {
            if let Some(end) = rest.find('`') {
                out.push(MdSpan::Code(&rest[..end]));
                s = &rest[end + 1..];
                continue;
            }
        }
        // Link: [label](url)
        if let Some(rest) = s.strip_prefix('[') {
            if let Some(close_br) = rest.find("](") {
                let after_open = &rest[close_br + 2..];
                if let Some(close_pa) = after_open.find(')') {
                    let label = &rest[..close_br];
                    let url = &after_open[..close_pa];
                    if !url.is_empty() {
                        out.push(MdSpan::Link { label, url });
                        s = &after_open[close_pa + 1..];
                        continue;
                    }
                }
            }
        }
        // Bold: **...** or __...__
        if let Some(delim) = if s.starts_with("**") {
            Some("**")
        } else if s.starts_with("__") {
            Some("__")
        } else {
            None
        } {
            let rest = &s[2..];
            if let Some(end) = rest.find(delim) {
                if end > 0 {
                    out.push(MdSpan::Bold(&rest[..end]));
                    s = &rest[end + 2..];
                    continue;
                }
            }
        }
        // Italic: *...* or _..._
        if let Some(delim) = if s.starts_with('*') {
            Some('*')
        } else if s.starts_with('_') {
            Some('_')
        } else {
            None
        } {
            let rest = &s[1..];
            if let Some(end) = rest.find(delim) {
                if end > 0 {
                    out.push(MdSpan::Italic(&rest[..end]));
                    s = &rest[end + 1..];
                    continue;
                }
            }
        }
        // Unmatched marker: emit one UTF-8 character as plain text and advance.
        let ch_len = s.chars().next().map_or(1, char::len_utf8);
        out.push(MdSpan::Text(&s[..ch_len]));
        s = &s[ch_len..];
    }
    out
}

fn render_inline_md(ui: &mut Ui, theme: &Theme, text: &str, size: f32, base_color: egui::Color32) {
    let spans = parse_inline_markdown(text);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().item_spacing.y = 2.0;
        for span in spans {
            match span {
                MdSpan::Text(t) => {
                    ui.label(RichText::new(t).size(size).color(base_color));
                }
                MdSpan::Bold(t) => {
                    ui.label(
                        RichText::new(t)
                            .font(crate::theme::semibold_font(size))
                            .color(theme.text_primary),
                    );
                }
                MdSpan::Italic(t) => {
                    ui.label(RichText::new(t).size(size).italics().color(base_color));
                }
                MdSpan::Code(t) => {
                    ui.label(
                        RichText::new(t)
                            .monospace()
                            .size((size - 0.5).max(10.0))
                            .background_color(theme.surface_elevated)
                            .color(theme.text_primary),
                    );
                }
                MdSpan::Link { label, url } => {
                    ui.hyperlink_to(RichText::new(label).size(size).color(theme.accent_hover), url);
                }
            }
        }
    });
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    if trimmed.len() < 3 {
        return false;
    }
    let bytes = trimmed.as_bytes();
    let ch = bytes[0];
    (ch == b'-' || ch == b'*' || ch == b'_') && bytes.iter().all(|&b| b == ch || b == b' ')
}

fn split_ordered_list(trimmed: &str) -> Option<(&str, &str)> {
    let dot = trimmed.find(". ")?;
    let prefix = &trimmed[..dot];
    if !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit()) {
        Some((prefix, &trimmed[dot + 2..]))
    } else {
        None
    }
}

fn render_markdown(ui: &mut Ui, theme: &Theme, md: &str) {
    let mut in_code_block = false;
    let mut code_lines: Vec<&str> = Vec::new();

    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            if in_code_block {
                let block = code_lines.join("\n");
                code_lines.clear();
                egui::Frame::new()
                    .fill(theme.surface_elevated)
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(block)
                                    .monospace()
                                    .size(11.0)
                                    .color(theme.text_primary),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(4.0);
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            continue;
        }
        if in_code_block {
            code_lines.push(raw_line);
            continue;
        }
        if trimmed.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if is_horizontal_rule(trimmed) {
            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);
            continue;
        }
        // Headings (#, ##, ###, ####)
        let level = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&level) {
            let rest = &trimmed[level..];
            if let Some(heading_text) = rest.strip_prefix(' ') {
                let size = match level {
                    1 => 15.0,
                    2 => 14.0,
                    3 => 13.0,
                    _ => 12.0,
                };
                ui.add_space(if level <= 2 { 5.0 } else { 3.0 });
                render_inline_md(ui, theme, heading_text.trim(), size, theme.text_primary);
                ui.add_space(1.0);
                continue;
            }
        }
        // Blockquote
        if let Some(quote) = trimmed.strip_prefix("> ") {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("│").color(theme.accent));
                render_inline_md(ui, theme, quote.trim(), 12.0, theme.text_muted);
            });
            continue;
        }
        // Unordered bullet list
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            ui.horizontal_top(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("•").size(12.0).color(theme.accent_hover));
                ui.add_space(4.0);
                render_inline_md(ui, theme, item.trim(), 12.0, theme.text_secondary);
            });
            continue;
        }
        // Ordered list
        if let Some((num, item)) = split_ordered_list(trimmed) {
            ui.horizontal_top(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("{num}.")).size(12.0).color(theme.accent_hover));
                ui.add_space(4.0);
                render_inline_md(ui, theme, item.trim(), 12.0, theme.text_secondary);
            });
            continue;
        }
        // Regular paragraph line
        render_inline_md(ui, theme, trimmed, 12.0, theme.text_secondary);
    }

    // Flush unclosed fenced code block gracefully.
    if in_code_block && !code_lines.is_empty() {
        let block = code_lines.join("\n");
        egui::Frame::new()
            .fill(theme.surface_elevated)
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(block)
                        .monospace()
                        .size(11.0)
                        .color(theme.text_primary),
                );
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_inline_markdown_handles_mixed_and_unclosed_tokens() {
        assert_eq!(
            parse_inline_markdown("Fix **crash** in `crop` *now* [docs](https://example.com)"),
            vec![
                MdSpan::Text("Fix "),
                MdSpan::Bold("crash"),
                MdSpan::Text(" in "),
                MdSpan::Code("crop"),
                MdSpan::Text(" "),
                MdSpan::Italic("now"),
                MdSpan::Text(" "),
                MdSpan::Link {
                    label: "docs",
                    url: "https://example.com"
                },
            ]
        );
        // Unclosed markers must never panic (including multibyte UTF-8).
        let unclosed = parse_inline_markdown("Ciao *mondo `codice [x](https://a");
        assert!(!unclosed.is_empty());
        assert!(parse_inline_markdown("").is_empty());
    }
}
