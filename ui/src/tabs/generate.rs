use crate::image_util;
use crate::json_renderer::ParsedVinylJson;
use crate::theme::{semibold_font, Theme, SHELL_GAP, SPLIT_GAP};
use crate::widgets;
use egui::{CornerRadius, Frame, Margin, RichText, Sense, StrokeKind, TextureHandle, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct ImageEntry {
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct SettingProfile {
    pub label: String,
    pub description: String,
    pub values: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct GpuDevice {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct CustomParams {
    pub enabled: bool,
    pub stop_at: String,
    pub max_resolution: String,
    pub random_samples: String,
    pub mutated_samples: String,
    pub save_at: String,
    pub preprocess_mode: String,
    pub shape_mode: String,
    pub batch_k: String,
    pub perceptual_weight: f32,
    pub enable_gradients: bool,
    pub enable_skew: bool,
    pub force_opaque: bool,
}

impl Default for CustomParams {
    fn default() -> Self {
        Self {
            enabled: false,
            stop_at: "2600".to_string(),
            max_resolution: "2560".to_string(),
            random_samples: "212000".to_string(),
            mutated_samples: "6144".to_string(),
            save_at: "650,1300,1950,2600".to_string(),
            preprocess_mode: "none".to_string(),
            shape_mode: "dynamic".to_string(),
            batch_k: "2".to_string(),
            perceptual_weight: 0.62,
            enable_gradients: true,
            enable_skew: true,
            force_opaque: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SubjectDetailMode {
    Auto,
    Manual,
}

pub struct GenerateState {
    pub images: Vec<ImageEntry>,
    pub selected_image: Option<String>,
    pub settings: Vec<SettingProfile>,
    pub selected_profile_idx: usize,
    pub custom_quality_profile_idx: usize,
    pub gpu_devices: Vec<GpuDevice>,
    pub selected_gpu_key: String,
    pub parallel_jobs: usize,
    pub max_parallel_jobs: usize,
    pub custom: CustomParams,
    pub subject_focus_enabled: bool,
    pub subject_detail_mode: SubjectDetailMode,
    pub subject_detail: f32,
    pub bg_detail: f32,
    pub subject_show_overlay: bool,
    pub subject_status: String,
    pub preview_texture: Option<TextureHandle>,
    pub preview_overlay_texture: Option<TextureHandle>,
    pub preview_vinyl: Option<Arc<ParsedVinylJson>>,
    pub preview_vinyl_for: Option<String>,
    pub preview_vinyl_mtime: Option<std::time::SystemTime>,
    pub showing_live_preview: bool,
    pub preview_label: String,
    pub last_generated_json: Option<String>,
    pub paused_preview_json: Option<String>,
    pub preview_bg: widgets::PreviewBgMode,
    pub preview_custom_rgb: [u8; 3],
}

impl Default for GenerateState {
    fn default() -> Self {
        Self {
            images: Vec::new(),
            selected_image: None,
            settings: Vec::new(),
            selected_profile_idx: 3,
            custom_quality_profile_idx: 3,
            gpu_devices: Vec::new(),
            selected_gpu_key: String::new(),
            parallel_jobs: 1,
            max_parallel_jobs: 4,
            custom: CustomParams::default(),
            subject_focus_enabled: false,
            subject_detail_mode: SubjectDetailMode::Auto,
            subject_detail: 2.00,
            bg_detail: 0.55,
            subject_show_overlay: true,
            subject_status: "Select an image to detect subject".to_string(),
            preview_texture: None,
            preview_overlay_texture: None,
            preview_vinyl: None,
            preview_vinyl_for: None,
            preview_vinyl_mtime: None,
            showing_live_preview: false,
            preview_label: String::new(),
            last_generated_json: None,
            paused_preview_json: None,
            preview_bg: widgets::PreviewBgMode::Checker,
            preview_custom_rgb: [0x24, 0x63, 0xeb],
        }
    }
}

impl GenerateState {
    fn high_profile_idx(&self) -> usize {
        self.settings
            .iter()
            .position(|p| p.label.to_ascii_lowercase().starts_with("4."))
            .unwrap_or_else(|| 3.min(self.settings.len().saturating_sub(1)))
    }

    pub fn sync_custom_from_profile(&mut self) {
        self.sync_custom_from_profile_idx(self.selected_profile_idx, false);
        let is_layer_only_bump = self
            .settings
            .get(self.selected_profile_idx)
            .is_some_and(|p| widgets::preset_info_tooltip(&p.label).is_some());
        self.custom_quality_profile_idx = if is_layer_only_bump {
            self.high_profile_idx()
        } else {
            self.selected_profile_idx
        };
    }

    pub fn sync_custom_from_profile_idx(&mut self, idx: usize, keep_layers: bool) {
        let Some(prof) = self.settings.get(idx) else {
            return;
        };
        let prev_stop_at = self.custom.stop_at.clone();
        let get = |k: &str, d: &str| {
            prof.values
                .get(k)
                .map(String::as_str)
                .unwrap_or(d)
                .to_string()
        };
        self.custom.stop_at = if keep_layers && !prev_stop_at.trim().is_empty() {
            prev_stop_at
        } else {
            get("stopAt", "2600")
        };
        self.custom.max_resolution = get("maxResolution", "2560");
        self.custom.random_samples = get("randomSamples", "212000");
        self.custom.mutated_samples = get("mutatedSamples", "6144");
        self.custom.save_at = get("saveAt", "650,1300,1950,2600");
        self.custom.preprocess_mode = get("preprocessMode", "none");
        self.custom.shape_mode = get("shapeMode", "dynamic");
        self.custom.batch_k = get("batchK", "2");
        self.custom.perceptual_weight = get("perceptualWeight", "0.62").parse().unwrap_or(0.62);
        self.custom.enable_gradients = get("enableGradients", "true") == "true";
        self.custom.enable_skew = get("enableSkew", "true") == "true";
        self.custom.force_opaque = get("forceOpaqueShapes", "false") == "true";
    }

    pub fn summary_line(&self) -> String {
        let samples_raw: f64 = self.custom.random_samples.trim().parse().unwrap_or(0.0);
        let samples_txt = if samples_raw >= 1000.0 {
            format!("{}k", (samples_raw / 1000.0).round() as u64)
        } else {
            format!("{}", samples_raw as u64)
        };
        let batch_txt = if self.custom.batch_k.trim() == "0" || self.custom.batch_k.trim().is_empty() {
            "Batch K Auto".to_string()
        } else {
            format!("Batch K {}", self.custom.batch_k.trim())
        };
        let mut parts = vec![
            format!("{} L", self.custom.stop_at.trim()),
            format!("{}px", self.custom.max_resolution.trim()),
            format!("{samples_txt} samples"),
            self.custom.shape_mode.clone(),
            batch_txt,
        ];
        if self.custom.perceptual_weight > 0.001 {
            parts.push(format!("Edge {:.2}", self.custom.perceptual_weight));
        }
        parts.join(" · ")
    }

    pub fn custom_values_json(&self) -> Value {
        json!({
            "stopAt": self.custom.stop_at,
            "maxResolution": self.custom.max_resolution,
            "randomSamples": self.custom.random_samples,
            "mutatedSamples": self.custom.mutated_samples,
            "saveAt": self.custom.save_at,
            "preprocessMode": self.custom.preprocess_mode,
            "shapeMode": self.custom.shape_mode,
            "batchK": self.custom.batch_k,
            "perceptualWeight": format!("{:.2}", self.custom.perceptual_weight),
            "enableGradients": if self.custom.enable_gradients { "true" } else { "false" },
            "enableSkew": if self.custom.enable_skew { "true" } else { "false" },
            "forceOpaqueShapes": if self.custom.force_opaque { "true" } else { "false" },
        })
    }

    pub fn modified_count(&self) -> usize {
        let Some(prof) = self.settings.get(self.selected_profile_idx) else {
            return 0;
        };
        let mut n = 0usize;
        let check = |k: &str, d: &str, v: &str| {
            prof.values.get(k).map(String::as_str).unwrap_or(d) != v
        };
        if check("stopAt", "2600", self.custom.stop_at.trim()) {
            n += 1;
        }
        if check("maxResolution", "2560", self.custom.max_resolution.trim()) {
            n += 1;
        }
        if check("randomSamples", "212000", self.custom.random_samples.trim()) {
            n += 1;
        }
        if check("mutatedSamples", "6144", self.custom.mutated_samples.trim()) {
            n += 1;
        }
        if check("saveAt", "650,1300,1950,2600", self.custom.save_at.trim()) {
            n += 1;
        }
        if check("preprocessMode", "none", &self.custom.preprocess_mode) {
            n += 1;
        }
        if check("shapeMode", "dynamic", &self.custom.shape_mode) {
            n += 1;
        }
        if check("batchK", "2", self.custom.batch_k.trim()) {
            n += 1;
        }
        let base_pw: f32 = prof
            .values
            .get("perceptualWeight")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.62);
        if (self.custom.perceptual_weight - base_pw).abs() > 0.005 {
            n += 1;
        }
        if check(
            "enableGradients",
            "true",
            if self.custom.enable_gradients { "true" } else { "false" },
        ) {
            n += 1;
        }
        if check(
            "enableSkew",
            "true",
            if self.custom.enable_skew { "true" } else { "false" },
        ) {
            n += 1;
        }
        if check(
            "forceOpaqueShapes",
            "false",
            if self.custom.force_opaque { "true" } else { "false" },
        ) {
            n += 1;
        }
        n
    }
}

pub enum GenerateAction {
    Call { method: &'static str, args: Value },
    SelectImage(String),
    AddLocalImages(Vec<String>),
    OpenCropImage(String),
    OpenCropJson(String),
    OpenSubjectModal(String),
    OpenInGamePreview(String),
    OpenSavePresetModal,
}

fn open_image_picker(actions: &mut Vec<GenerateAction>) {
    if let Some(files) = rfd::FileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "bmp"])
        .pick_files()
    {
        let paths: Vec<String> = files
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        actions.push(GenerateAction::AddLocalImages(paths));
    }
}

pub fn draw(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut GenerateState,
    generation_running: bool,
    generation_paused: bool,
    can_generate: bool,
    actions: &mut Vec<GenerateAction>,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height().max(220.0);

    match widgets::compute_split_layout(total_w, total_h, 300.0, 200.0) {
        widgets::SplitLayout::SideBySide { left_w, right_w } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SPLIT_GAP;
                draw_controls(
                    ui,
                    theme,
                    state,
                    generation_running,
                    generation_paused,
                    can_generate,
                    left_w,
                    total_h,
                    actions,
                );
                draw_preview(
                    ui,
                    theme,
                    state,
                    generation_running,
                    generation_paused,
                    right_w,
                    total_h,
                    actions,
                );
            });
        }
        widgets::SplitLayout::Stacked {
            width,
            preview_h,
            controls_h,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPLIT_GAP;
                draw_preview(
                    ui,
                    theme,
                    state,
                    generation_running,
                    generation_paused,
                    width,
                    preview_h,
                    actions,
                );
                draw_controls(
                    ui,
                    theme,
                    state,
                    generation_running,
                    generation_paused,
                    can_generate,
                    width,
                    controls_h,
                    actions,
                );
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_controls(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut GenerateState,
    generation_running: bool,
    generation_paused: bool,
    can_generate: bool,
    left_w: f32,
    total_h: f32,
    actions: &mut Vec<GenerateAction>,
) {
    let scroll_bar_reserve = 10.0;
    let card_outer_w = (left_w - scroll_bar_reserve).max(120.0);
    let queue_max_h = (total_h * 0.28).clamp(110.0, 240.0);

    // LEFT COLUMN (scrollable cards + pinned action dock at bottom)
    ui.allocate_ui_with_layout(
        Vec2::new(left_w, total_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_max_width(left_w);
            let action_bar_h = 58.0;
            let scroll_h = (total_h - action_bar_h - SHELL_GAP).max(80.0);

            ui.allocate_ui(Vec2::new(left_w, scroll_h), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("gen_left_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Card 1: Source Images
                        widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                            widgets::card_header_actions(ui, theme, "Step 1 - Choose images", |ui| {
                                if widgets::small_button(ui, theme, "Add images", true).clicked() {
                                    open_image_picker(actions);
                                }
                            });
                                ui.add_space(6.0);

                                // Clickable dropzone (matches original UI behavior)
                                let dz_resp = Frame::new()
                                    .fill(theme.surface_recessed)
                                    .stroke(theme.border_stroke())
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(12, 12))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.vertical_centered(|ui| {
                                            ui.label(
                                                RichText::new(
                                                    "Add PNG/JPG/BMP images or drop them here.",
                                                )
                                                .size(12.0)
                                                .color(theme.text_secondary),
                                            );
                                            ui.label(
                                                RichText::new(
                                                    "JSON is saved in out/<name>/<ext>/; source images are backed up to image/<ext>/.",
                                                )
                                                .small()
                                                .color(theme.text_muted),
                                            );
                                        });
                                    })
                                    .response;
                                let dz_click = ui.interact(
                                    dz_resp.rect,
                                    ui.id().with("gen_dropzone_click"),
                                    Sense::click(),
                                );
                                if dz_click.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    ui.painter().rect_stroke(
                                        dz_resp.rect,
                                        CornerRadius::same(12),
                                        theme.accent_stroke(),
                                        StrokeKind::Inside,
                                    );
                                }
                                if dz_click.clicked() {
                                    open_image_picker(actions);
                                }

                                ui.add_space(6.0);

                                // Queue list (strict non-overlapping truncation + fixed action buttons)
                                widgets::recessed_frame(theme).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if state.images.is_empty() {
                                        ui.label(
                                            RichText::new("Select an image or JSON to preview it here.")
                                                .small()
                                                .color(theme.text_muted),
                                        );
                                    } else {
                                        let mut select_p: Option<String> = None;
                                        let mut open_prev_p: Option<String> = None;
                                        let mut remove_p: Option<String> = None;
                                        let mut crop_p: Option<String> = None;
                                        egui::ScrollArea::vertical()
                                            .id_salt("gen_queue_scroll")
                                            .max_height(queue_max_h)
                                            .show(ui, |ui| {
                                                for item in &state.images {
                                                    let is_sel = state.selected_image.as_deref()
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
                                            actions.push(GenerateAction::SelectImage(p));
                                        }
                                        if let Some(p) = open_prev_p {
                                            actions.push(GenerateAction::OpenInGamePreview(p));
                                        }
                                        if let Some(p) = crop_p {
                                            actions.push(GenerateAction::OpenCropImage(p));
                                        }
                                        if let Some(p) = remove_p {
                                            let removed_selected =
                                                state.selected_image.as_deref() == Some(p.as_str());
                                            state.images.retain(|i| i.path != p);
                                            actions.push(GenerateAction::Call {
                                                method: "remove_image",
                                                args: json!([p]),
                                            });
                                            if removed_selected {
                                                state.selected_image = None;
                                                state.preview_texture = None;
                                                state.preview_overlay_texture = None;
                                                state.preview_vinyl = None;
                                                state.preview_vinyl_for = None;
                                                state.preview_vinyl_mtime = None;
                                                state.showing_live_preview = false;
                                                state.preview_label.clear();
                                                state.subject_status =
                                                    "Select an image to detect subject".to_string();
                                                if let Some(first) = state.images.first() {
                                                    actions.push(GenerateAction::SelectImage(
                                                        first.path.clone(),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                });
                            });

                            ui.add_space(SHELL_GAP);

                            // Card 2: Quality & GPU
                            widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                                widgets::card_header_actions(ui, theme, "Step 2 - Choose quality", |ui| {
                                    if widgets::small_button(ui, theme, "Open preset folder", true)
                                        .clicked()
                                    {
                                        actions.push(GenerateAction::Call {
                                            method: "open_preset_folder",
                                            args: json!([]),
                                        });
                                    }
                                    if widgets::small_button(ui, theme, "Import preset", true)
                                        .clicked()
                                    {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .add_filter("INI settings", &["ini"])
                                            .pick_file()
                                        {
                                            actions.push(GenerateAction::Call {
                                                method: "import_preset_file",
                                                args: json!([path.to_string_lossy().to_string()]),
                                            });
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                                let prev_idx = state.selected_profile_idx;
                                let sel_label = state
                                    .settings
                                    .get(state.selected_profile_idx)
                                    .map(|p| p.label.as_str())
                                    .unwrap_or("No profiles");
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Quality profile")
                                            .font(semibold_font(12.0))
                                            .color(theme.text_secondary),
                                    );
                                    widgets::preset_info_badge(ui, theme, sel_label);
                                });
                                egui::ComboBox::from_id_salt("gen_profile")
                                    .selected_text(sel_label)
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        widgets::compact_popup_spacing(ui);
                                        for (i, prof) in state.settings.iter().enumerate() {
                                            ui.selectable_value(
                                                &mut state.selected_profile_idx,
                                                i,
                                                &prof.label,
                                            );
                                        }
                                    });
                                if state.selected_profile_idx != prev_idx {
                                    state.sync_custom_from_profile();
                                }
                                if let Some(prof) = state.settings.get(state.selected_profile_idx) {
                                    ui.label(
                                        RichText::new(&prof.description)
                                            .small()
                                            .color(theme.text_muted),
                                    );
                                }

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("Graphics card")
                                        .font(semibold_font(12.0))
                                        .color(theme.text_secondary),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    let gpu_label = if state.selected_gpu_key.is_empty() {
                                        "Auto (best GPU)"
                                    } else {
                                        state
                                            .gpu_devices
                                            .iter()
                                            .find(|d| d.key == state.selected_gpu_key)
                                            .map(|d| d.label.as_str())
                                            .unwrap_or("Auto (best GPU)")
                                    };
                                    let mut next_gpu: Option<String> = None;
                                    let refresh_btn_w = ui
                                        .painter()
                                        .layout_no_wrap(
                                            "Refresh GPUs".to_string(),
                                            semibold_font(11.5),
                                            theme.text_primary,
                                        )
                                        .size()
                                        .x
                                        + 20.0;
                                    let avail_gpu_w = ui.available_width();
                                    let combo_w = if avail_gpu_w >= refresh_btn_w + 130.0 {
                                        avail_gpu_w - refresh_btn_w - 8.0
                                    } else {
                                        avail_gpu_w
                                    }
                                    .max(80.0);
                                    egui::ComboBox::from_id_salt("gen_gpu")
                                        .selected_text(gpu_label)
                                        .width(combo_w)
                                        .show_ui(ui, |ui| {
                                            widgets::compact_popup_spacing(ui);
                                            if ui
                                                .selectable_label(
                                                    state.selected_gpu_key.is_empty(),
                                                    "Auto (best GPU)",
                                                )
                                                .clicked()
                                            {
                                                next_gpu = Some(String::new());
                                            }
                                            for d in &state.gpu_devices {
                                                if ui
                                                    .selectable_label(
                                                        state.selected_gpu_key == d.key,
                                                        &d.label,
                                                    )
                                                    .clicked()
                                                {
                                                    next_gpu = Some(d.key.clone());
                                                }
                                            }
                                        });
                                    if let Some(k) = next_gpu {
                                        state.selected_gpu_key = k.clone();
                                        actions.push(GenerateAction::Call {
                                            method: "set_gpu_device",
                                            args: json!([k]),
                                        });
                                    }
                                    if widgets::small_button(ui, theme, "Refresh GPUs", true)
                                        .clicked()
                                    {
                                        actions.push(GenerateAction::Call {
                                            method: "refresh_gpu_devices",
                                            args: json!([]),
                                        });
                                    }
                                });
                                ui.label(
                                    RichText::new("Pick the GPU that runs the generator. Automatic lets the generator choose.")
                                        .small()
                                        .color(theme.text_muted),
                                );

                                ui.add_space(8.0);
                                {
                                    let max_p = state.max_parallel_jobs.clamp(1, 4);
                                    let opts: Vec<(usize, &str)> = (1..=max_p)
                                        .map(|n| match n {
                                            1 => (1, "1"),
                                            2 => (2, "2"),
                                            3 => (3, "3"),
                                            _ => (4, "4"),
                                        })
                                        .collect();
                                    let seg_w = widgets::segmented_control_width(ui, &opts);
                                    let row_w = ui.available_width();
                                    if row_w >= seg_w + 140.0 {
                                        let row_h = 38.0;
                                        let (row_rect, _) =
                                            ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::hover());

                                        let seg_rect = egui::Rect::from_min_max(
                                            egui::pos2(
                                                (row_rect.right() - seg_w).max(row_rect.left() + 80.0),
                                                row_rect.top(),
                                            ),
                                            row_rect.max,
                                        );
                                        let text_rect = egui::Rect::from_min_max(
                                            row_rect.min,
                                            egui::pos2(
                                                (seg_rect.left() - 12.0).max(row_rect.left() + 40.0),
                                                row_rect.bottom(),
                                            ),
                                        );

                                        ui.allocate_new_ui(
                                            egui::UiBuilder::new()
                                                .max_rect(text_rect)
                                                .layout(egui::Layout::top_down(egui::Align::Min)),
                                            |ui| {
                                                ui.label(
                                                    RichText::new("Parallel images")
                                                        .font(semibold_font(12.0))
                                                        .color(theme.text_primary),
                                                );
                                                ui.label(
                                                    RichText::new("Only helps with several images queued.")
                                                        .small()
                                                        .color(theme.text_muted),
                                                );
                                            },
                                        );

                                        ui.allocate_new_ui(
                                            egui::UiBuilder::new()
                                                .max_rect(seg_rect)
                                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                            |ui| {
                                                if widgets::segmented_control(
                                                    ui,
                                                    theme,
                                                    "gen_parallel_seg",
                                                    &opts,
                                                    &mut state.parallel_jobs,
                                                ) {
                                                    actions.push(GenerateAction::Call {
                                                        method: "set_parallel_jobs",
                                                        args: json!([state.parallel_jobs]),
                                                    });
                                                }
                                            },
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new("Parallel images")
                                                .font(semibold_font(12.0))
                                                .color(theme.text_primary),
                                        );
                                        ui.label(
                                            RichText::new("Only helps with several images queued.")
                                                .small()
                                                .color(theme.text_muted),
                                        );
                                        ui.add_space(4.0);
                                        if widgets::segmented_control(
                                            ui,
                                            theme,
                                            "gen_parallel_seg",
                                            &opts,
                                            &mut state.parallel_jobs,
                                        ) {
                                            actions.push(GenerateAction::Call {
                                                method: "set_parallel_jobs",
                                                args: json!([state.parallel_jobs]),
                                            });
                                        }
                                    }
                                }
                            });

                            ui.add_space(SHELL_GAP);

                            // Card 2b: Subject Detail Focus (matching original HTML layout)
                            widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                                ui.horizontal(|ui| {
                                    if widgets::ios_switch(
                                        ui,
                                        theme,
                                        &mut state.subject_focus_enabled,
                                        "Subject detail focus",
                                    )
                                    .changed()
                                    {
                                        let mode_str = match state.subject_detail_mode {
                                            SubjectDetailMode::Auto => "auto",
                                            SubjectDetailMode::Manual => "manual",
                                        };
                                        actions.push(GenerateAction::Call {
                                            method: "set_subject_focus_prefs",
                                            args: json!([state.subject_focus_enabled, mode_str]),
                                        });
                                        if state.subject_focus_enabled {
                                            if let Some(p) = &state.selected_image {
                                                actions.push(GenerateAction::Call {
                                                    method: "detect_subject_mask",
                                                    args: json!([p.clone(), false]),
                                                });
                                            }
                                        }
                                    }
                                    if state.subject_focus_enabled {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let mode_lbl = match state.subject_detail_mode {
                                                    SubjectDetailMode::Auto => "Auto",
                                                    SubjectDetailMode::Manual => "Manual",
                                                };
                                                widgets::badge_pill(ui, theme, mode_lbl, theme.accent);
                                            },
                                        );
                                    }
                                });

                                if state.subject_focus_enabled {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Detects the main subject and allocates more detail to it than the background.")
                                            .small()
                                            .color(theme.text_muted),
                                    );
                                    ui.add_space(6.0);

                                    let has_img = state.selected_image.is_some();
                                    widgets::truncated_badge_pill(
                                        ui,
                                        theme,
                                        &state.subject_status,
                                        ui.available_width(),
                                        if has_img {
                                            theme.text_secondary
                                        } else {
                                            theme.text_muted
                                        },
                                    );
                                    ui.add_space(5.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if widgets::primary_button(ui, theme, "Edit selection", has_img).clicked() {
                                            if let Some(p) = &state.selected_image {
                                                actions.push(GenerateAction::OpenSubjectModal(p.clone()));
                                            }
                                        }
                                        if widgets::small_button(ui, theme, "Re-detect", has_img).clicked() {
                                            if let Some(p) = &state.selected_image {
                                                actions.push(GenerateAction::Call {
                                                    method: "detect_subject_mask",
                                                    args: json!([p.clone(), true]),
                                                });
                                            }
                                        }
                                    });

                                    ui.add_space(6.0);
                                    if widgets::wrapped_checkbox(
                                        ui,
                                        theme,
                                        &mut state.subject_show_overlay,
                                        "Show subject overlay in preview",
                                    )
                                    .changed()
                                    {
                                        if state.subject_show_overlay {
                                            state.showing_live_preview = false;
                                        }
                                    }
                                    ui.add_space(6.0);

                                    ui.label(
                                        RichText::new("Detail balance")
                                            .font(semibold_font(12.0))
                                            .color(theme.text_secondary),
                                    );
                                    let opts = [
                                        (SubjectDetailMode::Auto, "Auto (preset)"),
                                        (SubjectDetailMode::Manual, "Manual"),
                                    ];
                                    if widgets::segmented_control(
                                        ui,
                                        theme,
                                        "subj_mode_seg",
                                        &opts,
                                        &mut state.subject_detail_mode,
                                    ) {
                                        let mode_str = match state.subject_detail_mode {
                                            SubjectDetailMode::Auto => "auto",
                                            SubjectDetailMode::Manual => "manual",
                                        };
                                        actions.push(GenerateAction::Call {
                                            method: "set_subject_focus_prefs",
                                            args: json!([state.subject_focus_enabled, mode_str]),
                                        });
                                    }

                                    ui.add_space(8.0);
                                    let col_gap = 10.0;
                                    let avail_subj_w = ui.available_width();
                                    let two_col_subj = avail_subj_w >= 270.0;
                                    let half_w = if two_col_subj {
                                        ((avail_subj_w - col_gap) * 0.5).max(80.0)
                                    } else {
                                        avail_subj_w.max(80.0)
                                    };
                                    let sl_w = (half_w - 46.0).max(48.0);
                                    ui.add_enabled_ui(
                                        state.subject_detail_mode == SubjectDetailMode::Manual,
                                        |ui| {
                                            let draw_subj_slider = |ui: &mut Ui, w: f32, val: &mut f32| {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(w, 46.0),
                                                    egui::Layout::top_down(egui::Align::Min),
                                                    |ui| {
                                                        ui.set_max_width(w);
                                                        ui.label(
                                                            RichText::new("Subject detail")
                                                                .font(semibold_font(11.8))
                                                                .color(theme.text_secondary),
                                                        );
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().slider_width = sl_w;
                                                            ui.add(
                                                                egui::Slider::new(val, 1.0..=3.5)
                                                                    .show_value(false),
                                                            );
                                                            ui.label(
                                                                RichText::new(format!("{:.2}x", *val))
                                                                    .monospace()
                                                                    .size(11.0)
                                                                    .color(theme.text_muted),
                                                            );
                                                        });
                                                    },
                                                );
                                            };
                                            let draw_bg_slider = |ui: &mut Ui, w: f32, val: &mut f32| {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(w, 46.0),
                                                    egui::Layout::top_down(egui::Align::Min),
                                                    |ui| {
                                                        ui.set_max_width(w);
                                                        ui.label(
                                                            RichText::new("Background detail")
                                                                .font(semibold_font(11.8))
                                                                .color(theme.text_secondary),
                                                        );
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().slider_width = sl_w;
                                                            ui.add(
                                                                egui::Slider::new(val, 0.2..=1.0)
                                                                    .show_value(false),
                                                            );
                                                            ui.label(
                                                                RichText::new(format!("{:.2}x", *val))
                                                                    .monospace()
                                                                    .size(11.0)
                                                                    .color(theme.text_muted),
                                                            );
                                                        });
                                                    },
                                                );
                                            };
                                            if two_col_subj {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = col_gap;
                                                    draw_subj_slider(ui, half_w, &mut state.subject_detail);
                                                    draw_bg_slider(ui, half_w, &mut state.bg_detail);
                                                });
                                            } else {
                                                draw_subj_slider(ui, half_w, &mut state.subject_detail);
                                                ui.add_space(4.0);
                                                draw_bg_slider(ui, half_w, &mut state.bg_detail);
                                            }
                                        },
                                    );
                                }
                            });

                            ui.add_space(SHELL_GAP);

                            // Card 3: Use custom settings (2-column grid matching original HTML)
                            widgets::left_column_card(ui, theme, card_outer_w, |ui| {
                                let mod_n = state.modified_count();
                                ui.horizontal(|ui| {
                                    widgets::ios_switch(
                                        ui,
                                        theme,
                                        &mut state.custom.enabled,
                                        "Use custom settings",
                                    );
                                    if state.custom.enabled && mod_n > 0 {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                widgets::badge_pill(
                                                    ui,
                                                    theme,
                                                    &format!("{mod_n} modified"),
                                                    theme.accent,
                                                );
                                            },
                                        );
                                    }
                                });
                                ui.add_space(5.0);
                                ui.label(
                                    RichText::new(state.summary_line())
                                        .monospace()
                                        .size(11.0)
                                        .color(theme.text_muted),
                                );

                                if state.custom.enabled {
                                    ui.add_space(6.0);
                                    if state.custom_quality_profile_idx >= state.settings.len() && !state.settings.is_empty() {
                                        state.custom_quality_profile_idx = state.selected_profile_idx.min(state.settings.len() - 1);
                                    }
                                    let prev_custom_prof = state.custom_quality_profile_idx;
                                    let custom_prof_label = state
                                        .settings
                                        .get(state.custom_quality_profile_idx)
                                        .map(|p| p.label.as_str())
                                        .unwrap_or("No profiles");
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Preset quality (keeps layers)")
                                                .font(semibold_font(11.5))
                                                .color(theme.text_secondary),
                                        );
                                        widgets::preset_info_badge(ui, theme, custom_prof_label);
                                    });
                                    egui::ComboBox::from_id_salt("gen_custom_profile_quality")
                                        .selected_text(custom_prof_label)
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            widgets::compact_popup_spacing(ui);
                                            for (i, prof) in state.settings.iter().enumerate() {
                                                ui.selectable_value(
                                                    &mut state.custom_quality_profile_idx,
                                                    i,
                                                    &prof.label,
                                                );
                                            }
                                        });
                                    if state.custom_quality_profile_idx != prev_custom_prof {
                                        state.sync_custom_from_profile_idx(state.custom_quality_profile_idx, true);
                                    }
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if widgets::small_button(ui, theme, "Reset", mod_n > 0)
                                            .clicked()
                                        {
                                            state.sync_custom_from_profile();
                                        }
                                        if widgets::small_button(ui, theme, "Save as preset", true)
                                            .clicked()
                                        {
                                            actions.push(GenerateAction::OpenSavePresetModal);
                                        }
                                    });
                                    ui.add_space(8.0);
                                    let col_gap = 10.0;
                                    let avail_custom_w = ui.available_width();
                                    let two_col_custom = avail_custom_w >= 280.0;
                                    let half_w = if two_col_custom {
                                        ((avail_custom_w - col_gap) * 0.5).max(90.0)
                                    } else {
                                        avail_custom_w.max(90.0)
                                    };

                                    let field_pair = |ui: &mut Ui,
                                                      l1: &str,
                                                      v1: &mut String,
                                                      l2: &str,
                                                      v2: &mut String| {
                                        let draw_one = |ui: &mut Ui, lbl: &str, val: &mut String| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(half_w, 50.0),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| {
                                                    ui.set_max_width(half_w);
                                                    ui.label(
                                                        RichText::new(lbl)
                                                            .font(semibold_font(11.8))
                                                            .color(theme.text_secondary),
                                                    );
                                                    widgets::styled_text_edit(
                                                        ui,
                                                        theme,
                                                        val,
                                                        "",
                                                        true,
                                                        half_w,
                                                    );
                                                },
                                            );
                                        };
                                        if two_col_custom {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = col_gap;
                                                draw_one(ui, l1, v1);
                                                draw_one(ui, l2, v2);
                                            });
                                        } else {
                                            draw_one(ui, l1, v1);
                                            ui.add_space(4.0);
                                            draw_one(ui, l2, v2);
                                        }
                                        ui.add_space(6.0);
                                    };

                                    field_pair(ui, "Output layers", &mut state.custom.stop_at, "Max resolution", &mut state.custom.max_resolution);
                                    field_pair(ui, "Random samples", &mut state.custom.random_samples, "Mutated samples", &mut state.custom.mutated_samples);

                                    // Save checkpoints + Preprocess mode
                                    let draw_save_ckpt = |ui: &mut Ui, w: f32, val: &mut String| {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(w, 50.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_max_width(w);
                                                ui.label(
                                                    RichText::new("Save checkpoints")
                                                        .font(semibold_font(11.8))
                                                        .color(theme.text_secondary),
                                                );
                                                widgets::styled_text_edit(
                                                    ui,
                                                    theme,
                                                    val,
                                                    "300,600,...",
                                                    true,
                                                    w,
                                                );
                                            },
                                        );
                                    };
                                    let draw_preproc = |ui: &mut Ui, w: f32, val: &mut String| {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(w, 50.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_max_width(w);
                                                ui.label(
                                                    RichText::new("Preprocess mode")
                                                        .font(semibold_font(11.8))
                                                        .color(theme.text_secondary),
                                                );
                                                egui::ComboBox::from_id_salt("gen_preprocess_mode")
                                                    .selected_text(val.as_str())
                                                    .width(w)
                                                    .show_ui(ui, |ui| {
                                                        widgets::compact_popup_spacing(ui);
                                                        for pm in ["none", "luma_band"] {
                                                            ui.selectable_value(
                                                                val,
                                                                pm.to_string(),
                                                                pm,
                                                            );
                                                        }
                                                    });
                                            },
                                        );
                                    };
                                    if two_col_custom {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            draw_save_ckpt(ui, half_w, &mut state.custom.save_at);
                                            draw_preproc(ui, half_w, &mut state.custom.preprocess_mode);
                                        });
                                    } else {
                                        draw_save_ckpt(ui, half_w, &mut state.custom.save_at);
                                        ui.add_space(4.0);
                                        draw_preproc(ui, half_w, &mut state.custom.preprocess_mode);
                                    }
                                    ui.add_space(6.0);

                                    // Shape mode + Batch K
                                    let draw_shape_mode = |ui: &mut Ui, w: f32, val: &mut String| {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(w, 50.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_max_width(w);
                                                ui.label(
                                                    RichText::new("Shape mode")
                                                        .font(semibold_font(11.8))
                                                        .color(theme.text_secondary),
                                                );
                                                egui::ComboBox::from_id_salt("gen_shape_mode")
                                                    .selected_text(
                                                        [
                                                            ("dynamic", "Dynamic (All Primitives)"),
                                                            ("solid_dynamic", "Solid Dynamic (No Gradients)"),
                                                            ("ellipses", "Ellipses only"),
                                                            ("rectangles", "Rotated Rectangles only"),
                                                            ("triangles", "Rotated Triangles only"),
                                                            ("semicircles", "Half Circles only"),
                                                            ("right_triangles", "Right Triangles only"),
                                                            ("quarter_circles", "Quarter Circles only"),
                                                            ("concave_corners", "Concave Corners only"),
                                                            ("quarter_arcs", "Quarter Arcs only"),
                                                            ("gradients", "Soft Gradients only"),
                                                        ]
                                                        .iter()
                                                        .find(|(v, _)| *v == val.as_str())
                                                        .map(|(_, l)| (*l).to_string())
                                                        .unwrap_or_else(|| val.clone()),
                                                    )
                                                    .width(w)
                                                    .show_ui(ui, |ui| {
                                                        widgets::compact_popup_spacing(ui);
                                                        for (v, label) in [
                                                            ("dynamic", "Dynamic (All Primitives)"),
                                                            ("solid_dynamic", "Solid Dynamic (No Gradients)"),
                                                            ("ellipses", "Ellipses only"),
                                                            ("rectangles", "Rotated Rectangles only"),
                                                            ("triangles", "Rotated Triangles only"),
                                                            ("semicircles", "Half Circles only"),
                                                            ("right_triangles", "Right Triangles only"),
                                                            ("quarter_circles", "Quarter Circles only"),
                                                            ("concave_corners", "Concave Corners only"),
                                                            ("quarter_arcs", "Quarter Arcs only"),
                                                            ("gradients", "Soft Gradients only"),
                                                        ] {
                                                            ui.selectable_value(
                                                                val,
                                                                v.to_string(),
                                                                label,
                                                            );
                                                        }
                                                    });
                                            },
                                        );
                                    };
                                    let draw_batch_k = |ui: &mut Ui, w: f32, val: &mut String| {
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(w, 50.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_max_width(w);
                                                ui.label(
                                                    RichText::new("Batch K (parallel shapes)")
                                                        .font(semibold_font(11.8))
                                                        .color(theme.text_secondary),
                                                );
                                                let batch_disp = if val == "0" {
                                                    "Auto (1-12)".to_string()
                                                } else if val == "1" {
                                                    "1 (Sequential)".to_string()
                                                } else {
                                                    val.clone()
                                                };
                                                egui::ComboBox::from_id_salt("gen_batch_k")
                                                    .selected_text(batch_disp)
                                                    .width(w)
                                                    .show_ui(ui, |ui| {
                                                        widgets::compact_popup_spacing(ui);
                                                        for (v, label) in [
                                                            ("0", "Auto (1-12)"),
                                                            ("1", "1 (Sequential / Max quality)"),
                                                            ("2", "2"),
                                                            ("4", "4"),
                                                            ("8", "8"),
                                                            ("12", "12"),
                                                        ] {
                                                            ui.selectable_value(
                                                                val,
                                                                v.to_string(),
                                                                label,
                                                            );
                                                        }
                                                    });
                                            },
                                        );
                                    };
                                    if two_col_custom {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            draw_shape_mode(ui, half_w, &mut state.custom.shape_mode);
                                            draw_batch_k(ui, half_w, &mut state.custom.batch_k);
                                        });
                                    } else {
                                        draw_shape_mode(ui, half_w, &mut state.custom.shape_mode);
                                        ui.add_space(4.0);
                                        draw_batch_k(ui, half_w, &mut state.custom.batch_k);
                                    }
                                    ui.add_space(6.0);

                                    // Full-width Perceptual edge weight slider
                                    ui.label(
                                        RichText::new("Perceptual edge weight")
                                            .font(semibold_font(11.8))
                                            .color(theme.text_secondary),
                                    );
                                    ui.horizontal(|ui| {
                                        let sl_w = (ui.available_width() - 44.0).max(80.0);
                                        ui.spacing_mut().slider_width = sl_w;
                                        ui.add(
                                            egui::Slider::new(&mut state.custom.perceptual_weight, 0.0..=1.5)
                                                .show_value(false),
                                        );
                                        ui.label(
                                            RichText::new(format!("{:.2}", state.custom.perceptual_weight))
                                                .monospace()
                                                .size(11.0)
                                                .color(theme.text_muted),
                                        );
                                    });
                                    ui.add_space(6.0);
                                    widgets::wrapped_checkbox(
                                        ui,
                                        theme,
                                        &mut state.custom.enable_gradients,
                                        "Enable soft gradient shapes (smooth shading & skin)",
                                    );
                                    ui.add_space(3.0);
                                    widgets::wrapped_checkbox(
                                        ui,
                                        theme,
                                        &mut state.custom.enable_skew,
                                        "Enable native FH6 shape skew (shear)",
                                    );
                                    ui.add_space(3.0);
                                    widgets::wrapped_checkbox(
                                        ui,
                                        theme,
                                        &mut state.custom.force_opaque,
                                        "Force opaque shapes (alpha = 255)",
                                    );
                                }
                            });
                        });
                });

                // Pinned bottom action dock matching HTML reference (aligned to card_outer_w)
                ui.add_space(SHELL_GAP);
                widgets::sticky_dock_frame(theme).show(ui, |ui| {
                    let inner_w = (card_outer_w - 24.0).max(120.0);
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let folder_w = 36.0;
                        let pause_w = 36.0;
                        let compact_dock = inner_w < 385.0;
                        if generation_running {
                            let stop_w = (inner_w - pause_w - folder_w - 16.0).max(80.0);
                            let stop_lbl = if compact_dock {
                                "Stop"
                            } else {
                                "Stop current generation"
                            };
                            if widgets::danger_button_expanded(ui, theme, stop_lbl, true, stop_w)
                                .clicked()
                            {
                                actions.push(GenerateAction::Call {
                                    method: "stop_generate",
                                    args: json!([]),
                                });
                            }
                            let pause_tip = if generation_paused {
                                "Resume generation"
                            } else {
                                "Pause generation"
                            };
                            if widgets::pause_play_icon_button(ui, theme, generation_paused)
                                .on_hover_text(pause_tip)
                                .clicked()
                            {
                                actions.push(GenerateAction::Call {
                                    method: if generation_paused {
                                        "resume_generate"
                                    } else {
                                        "pause_generate"
                                    },
                                    args: json!([]),
                                });
                            }
                        } else {
                            let prim_w = (inner_w - folder_w - 8.0).max(80.0);
                            let prim_lbl = if compact_dock {
                                "Generate"
                            } else {
                                "Generate with current settings"
                            };
                            let can_start = !state.images.is_empty() && can_generate;
                            if widgets::primary_button_expanded(
                                ui,
                                theme,
                                prim_lbl,
                                can_start,
                                prim_w,
                            )
                            .clicked()
                            {
                                let active_prof_idx = if state.custom.enabled {
                                    state.custom_quality_profile_idx
                                } else {
                                    state.selected_profile_idx
                                };
                                let profile_label = state
                                    .settings
                                    .get(active_prof_idx)
                                    .or_else(|| state.settings.get(state.selected_profile_idx))
                                    .map(|p| p.label.clone())
                                    .unwrap_or_default();
                                let payload = json!({
                                    "profile_label": profile_label,
                                    "use_custom": state.custom.enabled,
                                    "custom_values": state.custom_values_json(),
                                    "subject_focus": {
                                        "enabled": state.subject_focus_enabled,
                                        "mode": match state.subject_detail_mode {
                                            SubjectDetailMode::Auto => "auto",
                                            SubjectDetailMode::Manual => "manual",
                                        },
                                        "subject_detail": state.subject_detail,
                                        "bg_detail": state.bg_detail,
                                    }
                                });
                                actions.push(GenerateAction::Call {
                                    method: "start_generate",
                                    args: json!([payload]),
                                });
                            }
                        }
                        if widgets::folder_icon_button(ui, theme)
                            .on_hover_text("Open output folder")
                            .clicked()
                        {
                            actions.push(GenerateAction::Call {
                                method: "open_output_folder",
                                args: json!([]),
                            });
                        }
                    });
                });
            },
        );
}

#[allow(clippy::too_many_arguments)]
fn draw_preview(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut GenerateState,
    generation_running: bool,
    generation_paused: bool,
    right_w: f32,
    total_h: f32,
    actions: &mut Vec<GenerateAction>,
) {
    // RIGHT COLUMN: strictly bounded Preview card (never overflows into status bar!)
    widgets::bounded_right_card(ui, theme, Vec2::new(right_w, total_h), |ui, inner_rect| {
        let wide_hdr = inner_rect.width() >= 560.0;
        let has_img = state.selected_image.is_some();
        let has_json = state.last_generated_json.is_some();

        let mut draw_action_btns = |ui: &mut Ui, state: &mut GenerateState| {
            if widgets::primary_button(ui, theme, "In-Game Preview", has_img).clicked() {
                if let Some(p) = &state.selected_image {
                    actions.push(GenerateAction::OpenInGamePreview(p.clone()));
                }
            }
            if has_json && widgets::small_button(ui, theme, "Crop JSON", true).clicked() {
                if let Some(jp) = &state.last_generated_json {
                    actions.push(GenerateAction::OpenCropJson(jp.clone()));
                }
            }
            if widgets::small_button(ui, theme, "Crop", has_img).clicked() {
                if let Some(p) = &state.selected_image {
                    actions.push(GenerateAction::OpenCropImage(p.clone()));
                }
            }
        };

        if wide_hdr {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Preview")
                        .font(semibold_font(13.0))
                        .color(theme.text_primary),
                );
                if !state.preview_label.is_empty() {
                    widgets::truncated_badge_pill(
                        ui,
                        theme,
                        &state.preview_label,
                        (inner_rect.width() * 0.28).clamp(64.0, 220.0),
                        theme.text_muted,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_action_btns(ui, state);
                    widgets::preview_bg_bar(
                        ui,
                        theme,
                        "gen_preview_bg_picker",
                        &mut state.preview_bg,
                        &mut state.preview_custom_rgb,
                    );
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Preview")
                        .font(semibold_font(13.0))
                        .color(theme.text_primary),
                );
                if !state.preview_label.is_empty() {
                    widgets::truncated_badge_pill(
                        ui,
                        theme,
                        &state.preview_label,
                        (inner_rect.width() - 90.0).max(64.0),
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
                    "gen_preview_bg_picker",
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
                    image_util::draw_checkerboard(&painter, stage_rect.shrink(1.0), 14.0);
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

            let show_vector = (!generation_running || generation_paused)
                && state.showing_live_preview
                && state.preview_vinyl.is_some();
            let active_tex = if !generation_running
                && !state.showing_live_preview
                && state.subject_focus_enabled
                && state.subject_show_overlay
            {
                state
                    .preview_overlay_texture
                    .as_ref()
                    .or(state.preview_texture.as_ref())
            } else {
                state.preview_texture.as_ref()
            };
            if (show_vector || active_tex.is_some()) && stage_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if stage_resp.clicked()
                && state.selected_image.is_some()
            {
                if let Some(p) = &state.selected_image {
                    actions.push(GenerateAction::OpenInGamePreview(p.clone()));
                }
            }
            if show_vector {
                if let Some(vinyl) = &state.preview_vinyl {
                    let cw = vinyl.width.max(1) as f32;
                    let ch = vinyl.height.max(1) as f32;
                    let pad = 12.0;
                    let max_w = (stage_rect.width() - pad * 2.0).max(10.0);
                    let max_h = (stage_rect.height() - pad * 2.0).max(10.0);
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
                }
            } else if let Some(tex) = active_tex {
                let img_size = tex.size_vec2();
                let pad = 12.0;
                let max_w = (stage_rect.width() - pad * 2.0).max(10.0);
                let max_h = (stage_rect.height() - pad * 2.0).max(10.0);
                let scale = (max_w / img_size.x.max(1.0)).min(max_h / img_size.y.max(1.0));
                let draw_size = img_size * scale;
                let img_rect = crate::image_util::snap_rect_to_pixels(
                    egui::Rect::from_center_size(stage_rect.center(), draw_size),
                    ui.ctx().pixels_per_point(),
                );
                painter.image(
                    tex.id(),
                    img_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                painter.text(
                    stage_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Select an image or JSON to preview it here.",
                    egui::FontId::proportional(13.0),
                    theme.text_muted,
                );
            }
            if state.selected_image.is_some() {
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
                    if let Some(p) = &state.selected_image {
                        actions.push(GenerateAction::OpenInGamePreview(p.clone()));
                    }
                }
            }
        });
}
