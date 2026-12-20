use crate::theme::Theme;
use crate::widgets;
use egui::{RichText, Ui};
use serde_json::{json, Value};

pub fn draw(ui: &mut Ui, theme: &Theme, release_url: &str, on_call: &mut dyn FnMut(&str, Value)) {
    egui::ScrollArea::vertical()
        .id_salt("tutorial_scroll")
        .show(ui, |ui| {
            let cards: &[(&str, &[&str])] = &[
                (
                    "1. Generate JSON",
                    &[
                        "Add PNG, JPG, or BMP images via the file picker or drag & drop them anywhere onto the window.",
                        "Pick one of the 6 presets (1. Draft through 6. Master) or enable Custom Settings to tune layer budget, resolution, samples, shape mode, batch K, and perceptual edge weight.",
                        "Optionally enable Subject Detail Focus to concentrate more shapes on the foreground subject.",
                    ],
                ),
                (
                    "2. Import into Forza Horizon 6",
                    &[
                        "Start Forza Horizon 6 and open Create Vinyl Group / Vinyl Group Editor.",
                        "Place a plain white sphere/circle template, Ungroup it, and note the exact layer count shown in-game.",
                        "Switch to the Import tab, enter that layer count, select your JSON, and click Import JSON (run as Administrator if Windows blocks process memory access).",
                    ],
                ),
                (
                    "3. Region Paint",
                    &[
                        "Load an image and run the First Pass to create a base vinyl layer stack.",
                        "Draw a closed polygon directly on the canvas to isolate an area that needs extra detail, then run a targeted Region Pass.",
                        "Use checkpoints to roll back or branch at any point, and save the final JSON.",
                    ],
                ),
                (
                    "4. Draw Studio & 5. Text Vinyl",
                    &[
                        "Draw Studio provides a built-in raster canvas with brush, eraser, line, rectangle, ellipse, flood fill, reference overlay, and undo/redo. Export straight into the Generate queue.",
                        "Text Vinyl converts Latin, Hanzi, Hiragana/Katakana, Hangul, and RTL text into FH6 layers with Windows system font discovery, glyph coverage checks, and live preview.",
                    ],
                ),
                (
                    "6. Full-Shape Export & Preview",
                    &[
                        "Use the Export tab to dump an existing FH6 Vinyl Group directly from game memory with exact shape types, transforms, and colors.",
                        "Click In-Game Preview on any image or JSON to inspect shapes inside exact FH6 vinyl bounds with pan and zoom.",
                    ],
                ),
            ];

            for (title, bullets) in cards {
                widgets::card_frame(theme).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    widgets::card_header(ui, theme, title, |_| {});
                    ui.add_space(6.0);
                    for line in *bullets {
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new("•").color(theme.accent).strong());
                            ui.add(
                                egui::Label::new(RichText::new(*line).color(theme.text_secondary))
                                    .wrap_mode(egui::TextWrapMode::Wrap),
                            );
                        });
                    }
                });
                ui.add_space(crate::theme::SHELL_GAP);
            }

            widgets::card_frame(theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::card_header(ui, theme, "Links & Releases", |_| {});
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if widgets::secondary_button(ui, theme, "Open GitHub Releases", !release_url.is_empty()).clicked() {
                        on_call("open_url", json!([release_url]));
                    }
                    if widgets::secondary_button(ui, theme, "Open Output Folder", true).clicked() {
                        on_call("open_output_folder", json!([]));
                    }
                });
            });
        });
}
