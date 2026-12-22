use crate::image_util::{self, AsyncImageDecoder, DecodeOutcome, ImageSlot};
use crate::modals::crop::{self, CropAction, CropBanner, CropModal};
use crate::modals::ingame_preview::{self, IgpAction, InGamePreviewModal};
use crate::modals::save_preset::{self, SavePresetModal, SavePresetResult};
use crate::modals::subject::{self, SubjectAction, SubjectModal};
use crate::modals::update::{self, UpdateAction, UpdateModal};
use crate::native_dispatch::NativeDispatcher;
use crate::rpc::BackendMsg;
use crate::tabs::draw::{self, DrawAction, DrawState};
use crate::tabs::export::{self, ExportAction, ExportState};
use crate::tabs::generate::{
    self, GenerateAction, GenerateState, GpuDevice, ImageEntry, SettingProfile, SubjectDetailMode,
};
use crate::tabs::import::{self, ImportAction, ImportState, JsonEntry};
use crate::tabs::region::{self, RegionAction, RegionCheckpoint, RegionState};
use crate::tabs::text::{self, TextAction, TextState};
use crate::tabs::tutorial;
use crate::theme::{self, semibold_font, Theme, SHELL_PAD_X, SHELL_PAD_Y, TOP_BAR_HEIGHT};
use crate::widgets::{self, StatusKind};
use egui::{CornerRadius, Frame, Margin, RichText, TextureHandle};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Generate,
    Import,
    Region,
    Draw,
    Text,
    Export,
    Tutorial,
}

struct PendingRpc {
    method: String,
    preview_slot: Option<ImageSlot>,
    target_path: Option<String>,
}

pub struct DecalLabApp {
    native: NativeDispatcher,
    egui_ctx: egui::Context,
    img_decoder: AsyncImageDecoder,
    bridge_status: String,
    pending: HashMap<u64, PendingRpc>,
    bench_target: Option<usize>,
    bench_samples_ms: Vec<f64>,

    theme: Theme,
    oled_mode: bool,
    icon_texture: Option<TextureHandle>,

    active_tab: ActiveTab,
    version: String,
    is_admin: bool,
    processes: Vec<String>,
    selected_process_idx: usize,
    generator_available: bool,
    active_backend: Option<String>,
    backend_pref: String,
    cuda_available: bool,
    generation_running: bool,
    generation_paused: bool,
    release_url: String,

    gen_state: GenerateState,
    import_state: ImportState,
    region_state: RegionState,
    draw_state: DrawState,
    text_state: TextState,
    export_state: ExportState,

    save_preset_modal: SavePresetModal,
    update_modal: UpdateModal,
    crop_modal: CropModal,
    subject_modal: SubjectModal,
    igp_modal: InGamePreviewModal,

    status_text: String,
    status_state: String,
    progress_pct: f32,
    progress_text: String,
    logs_open: bool,
    logs: Vec<String>,
}

fn read_json_canvas_dims(path: &Path) -> [u32; 2] {
    let ok_dim = |w: f64, h: f64| -> Option<[u32; 2]> {
        if w.is_finite() && h.is_finite() && (1.0..=16384.0).contains(&w.round()) && (1.0..=16384.0).contains(&h.round()) {
            Some([w.round() as u32, h.round() as u32])
        } else {
            None
        }
    };
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            let shapes = val
                .get("shapes")
                .and_then(Value::as_array)
                .or_else(|| val.as_array());
            if let Some(shapes) = shapes {
                if let Some(first) = shapes.first() {
                    if let Some(data) = first.get("data").and_then(Value::as_array) {
                        if data.len() >= 4 {
                            let w = data[2].as_f64().unwrap_or(0.0);
                            let h = data[3].as_f64().unwrap_or(0.0);
                            if let Some(d) = ok_dim(w, h) {
                                return d;
                            }
                        }
                    }
                }
            }
            let w = val.get("width").and_then(Value::as_f64).unwrap_or(0.0);
            let h = val.get("height").and_then(Value::as_f64).unwrap_or(0.0);
            if let Some(d) = ok_dim(w, h) {
                return d;
            }
        }
    }
    [1024, 1024]
}

impl DecalLabApp {
    pub fn new(cc: &eframe::CreationContext<'_>, standalone: bool, bench_target: Option<usize>) -> Self {
        theme::install_system_fonts(&cc.egui_ctx);
        let initial_theme = Theme::default();
        initial_theme.apply_to_ctx(&cc.egui_ctx);

        let img_decoder = AsyncImageDecoder::spawn(cc.egui_ctx.clone());

        let icon_texture = image_util::load_texture_from_bytes(
            &cc.egui_ctx,
            "brand_icon_tex",
            crate::APP_ICON_PNG,
            64,
        )
        .map(|(t, _)| t);

        let app_paths = decal_lab_core::paths::AppPaths::resolve();
        let native = NativeDispatcher::new(app_paths);
        let engine_available = native.engine_exe().is_file();
        let bridge_status = "Native Rust".to_string();
        let mut app = Self {
            native,
            egui_ctx: cc.egui_ctx.clone(),
            img_decoder,
            bridge_status,
            pending: HashMap::new(),
            bench_target,
            bench_samples_ms: Vec::with_capacity(bench_target.unwrap_or(0)),
            theme: initial_theme,
            oled_mode: true,
            icon_texture,
            active_tab: ActiveTab::Generate,
            version: decal_lab_core::updater::APP_VERSION.to_string(),
            is_admin: decal_lab_core::system::is_admin(),
            processes: decal_lab_core::system::list_game_processes()
                .into_iter()
                .map(|p| p.label)
                .collect(),
            selected_process_idx: 0,
            generator_available: engine_available,
            active_backend: None,
            backend_pref: "auto".to_string(),
            cuda_available: cfg!(windows) && Path::new(r"C:\Windows\System32\nvcuda.dll").is_file(),
            generation_running: false,
            generation_paused: false,
            release_url: String::new(),
            gen_state: GenerateState::default(),
            import_state: ImportState::default(),
            region_state: RegionState::default(),
            draw_state: DrawState::default(),
            text_state: TextState::default(),
            export_state: ExportState::default(),
            save_preset_modal: SavePresetModal::default(),
            update_modal: UpdateModal::default(),
            crop_modal: CropModal::default(),
            subject_modal: SubjectModal::default(),
            igp_modal: InGamePreviewModal::default(),
            status_text: "Ready".to_string(),
            status_state: String::new(),
            progress_pct: 0.0,
            progress_text: String::new(),
            logs_open: false,
            logs: Vec::new(),
        };

        let _ = standalone;
        app.call("get_initial_state", json!([]));
        app.call("start_background_checks", json!([]));

        app
    }

    fn status_kind(&self) -> StatusKind {
        match self.status_state.as_str() {
            "running" | "stopping" => return StatusKind::Running,
            "paused" | "stopped" => return StatusKind::Stopped,
            "failed" => return StatusKind::Error,
            "done" | "ready" => {
                if self.generator_available {
                    return StatusKind::Ready;
                }
            }
            _ => {}
        }
        let lower = self.status_text.to_ascii_lowercase();
        if self.generation_running || lower.contains("running") || lower.contains("generating") {
            StatusKind::Running
        } else if !self.generator_available || lower.contains("error") || lower.contains("fail") {
            StatusKind::Error
        } else if lower.contains("stopped") || lower.contains("cancel") {
            StatusKind::Stopped
        } else {
            StatusKind::Ready
        }
    }

    fn export_logs_to_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("decal-lab-log.txt")
            .add_filter("Text files", &["txt"])
            .add_filter("Log files", &["log"])
            .save_file()
        {
            let content = self.logs.join("\n");
            match std::fs::write(&path, content) {
                Ok(()) => self.push_log(format!("[logs] exported to {}", path.display())),
                Err(e) => self.push_log(format!("[logs] export failed: {e}")),
            }
        }
    }

    fn call(&mut self, method: &str, args: Value) {
        self.send_rpc(method, args, None);
    }

    fn send_rpc(&mut self, method: &str, args: Value, preview_slot: Option<ImageSlot>) {
        let target_path = match method {
            "detect_subject_mask" | "reset_subject_mask" | "save_subject_mask_edits" => {
                args.get(0).and_then(Value::as_str).map(ToString::to_string)
            }
            _ => None,
        };
        let id = self.native.handle(method, &args, &self.egui_ctx);
        self.pending.insert(
            id,
            PendingRpc {
                method: method.to_string(),
                preview_slot,
                target_path,
            },
        );
    }

    fn call_preview(&mut self, slot: ImageSlot, kind: &str, path: &str, force: bool) {
        self.send_rpc("get_preview", json!([kind, path, force]), Some(slot));
    }

    /// Drop pending requests and release every optimistic busy flag.
    fn on_bridge_lost(&mut self, reason: String) {
        self.bridge_status = format!("Disconnected: {reason}");
        self.push_log(format!("[backend] disconnected: {reason}"));
        self.pending.clear();
        self.export_state.exporting = false;
        self.region_state.running = false;
        self.text_state.generating = false;
        self.crop_modal.applying = false;
        self.crop_modal.loading = false;
        self.subject_modal.loading = false;
        if self.subject_modal.open && !self.subject_modal.has_valid_mask() {
            self.subject_modal.set_error("Bridge disconnected".to_string());
        }
        self.generation_running = false;
        self.status_text = "Bridge disconnected".to_string();
        self.status_state = "failed".to_string();
    }

    /// Releases the optimistic busy flag tied to `method` after a failed start.
    fn release_busy(&mut self, method: &str, msg: &str) {
        match method {
            "start_full_shape_export" => {
                self.export_state.exporting = false;
                if !msg.is_empty() {
                    self.export_state.notes = msg.to_string();
                }
            }
            "text_generate_typed" | "text_generate_trace" => self.text_state.generating = false,
            "region_start_first_pass" | "region_start_pass" => {
                self.region_state.running = false;
                if !msg.is_empty() {
                    self.region_state.status = msg.to_string();
                }
            }
            "edgesam_prepare" | "edgesam_predict" => {
                if self.subject_modal.open {
                    let err_opt = if msg.is_empty() { None } else { Some(msg.to_string()) };
                    self.subject_modal.set_sam_ready(false, err_opt);
                }
            }
            "detect_subject_mask" | "reset_subject_mask" | "save_subject_mask_edits" => {
                if self.subject_modal.open {
                    if !msg.is_empty() {
                        self.subject_modal.set_error(msg.to_string());
                    } else {
                        self.subject_modal.set_loading(false);
                    }
                }
            }
            _ => {}
        }
    }

    fn request_json_preview(&mut self, slot: ImageSlot, path: &str, max_dim: u32) {
        if slot == ImageSlot::ImportPreview {
            self.import_state.preview_requested_for = Some(path.to_string());
        }
        self.img_decoder
            .request_vinyl_file(slot, Path::new(path), max_dim);
    }

    fn open_crop_json(&mut self, p: String) {
        let dims = read_json_canvas_dims(Path::new(&p));
        let tex = if self.import_state.selected_json.as_deref() == Some(p.as_str()) {
            self.import_state.preview_texture.clone()
        } else {
            None
        };
        self.crop_modal.open_for_json(p.clone(), tex, dims);
        self.crop_modal.loading = true;
        self.request_json_preview(ImageSlot::CropJsonPreview, &p, 1400);
    }

    fn drain_backend(&mut self, ctx: &egui::Context) {
        loop {
            let msg = match self.native.try_recv() {
                Some(m) => m,
                None => break,
            };
            match msg {
                BackendMsg::Response {
                    id,
                    ok,
                    result,
                    error,
                } => {
                    let pending_entry = self.pending.remove(&id);
                    let method = pending_entry
                        .as_ref()
                        .map(|p| p.method.as_str())
                        .unwrap_or("");
                    let preview_slot = pending_entry.as_ref().and_then(|p| p.preview_slot);
                    let target_path = pending_entry.as_ref().and_then(|p| p.target_path.as_deref());
                    if !ok {
                        let err_msg = error.unwrap_or_else(|| "Unknown RPC error".to_string());
                        self.push_log(format!("[RPC error] {method}: {err_msg}"));
                        self.release_busy(method, &err_msg);
                        if method == "get_preview" && preview_slot == Some(ImageSlot::CropJsonPreview) {
                            self.crop_modal.loading = false;
                        }
                        if method == "crop_image" || method == "crop_json" {
                            self.crop_modal.applying = false;
                            self.crop_modal.result_banner = Some(CropBanner::Error(err_msg));
                        }
                        continue;
                    }
                    self.handle_response(method, preview_slot, target_path, &result, ctx);
                }
                BackendMsg::Event { event, payload } => {
                    self.handle_event(&event, &payload, ctx);
                }
                BackendMsg::Disconnected(reason) => {
                    self.on_bridge_lost(reason);
                    break;
                }
            }
        }
    }

    fn handle_response(
        &mut self,
        method: &str,
        preview_slot: Option<ImageSlot>,
        target_path: Option<&str>,
        result: &Value,
        ctx: &egui::Context,
    ) {
        match method {
            "get_initial_state" => self.apply_initial_state(result, ctx),
            "add_image_paths" | "remove_image" => self.apply_images(result, ctx),
            "add_json_paths" | "remove_json" | "use_generated_outputs" => {
                self.apply_json_files(result, ctx);
            }
            "get_preview" => {
                if preview_slot == Some(ImageSlot::GenPreviewVinyl) {
                    return;
                }
                if result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    if let Some(url) = result.get("data_url").and_then(Value::as_str) {
                        let slot = preview_slot.unwrap_or(match self.active_tab {
                            ActiveTab::Import => ImageSlot::ImportPreview,
                            ActiveTab::Export => ImageSlot::ExportPreview,
                            _ => ImageSlot::GenSource,
                        });
                        self.img_decoder
                            .request_data_url(slot, url.to_string(), String::new(), 1280);
                    } else if preview_slot == Some(ImageSlot::CropJsonPreview) {
                        self.crop_modal.loading = false;
                    }
                } else if preview_slot == Some(ImageSlot::CropJsonPreview) {
                    self.crop_modal.loading = false;
                }
            }
            "get_ingame_preview_data" => {
                if result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    let kind = result.get("kind").and_then(Value::as_str).unwrap_or("");
                    let src_path = result
                        .get("path")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let linked_json = result
                        .get("linked_json")
                        .and_then(Value::as_str)
                        .map(str::to_string);

                    // Match HTML behavior: opening In-Game Preview from Generate on an image
                    // that already has a generated JSON opens the JSON directly with a toggle back.
                    let preserve_links = (self.igp_modal.open
                        || self.igp_modal.linked_source_path.is_some())
                        && self.igp_modal.linked_source_path.is_some()
                        && self.igp_modal.linked_json_path.is_some();
                    if !preserve_links && kind == "image" {
                        if let Some(jp) = linked_json.clone() {
                            self.igp_modal.linked_source_path = Some(src_path);
                            self.igp_modal.linked_json_path = Some(jp.clone());
                            self.call("get_ingame_preview_data", json!(["json", jp]));
                            return;
                        }
                    }

                    let title = result
                        .get("name")
                        .or_else(|| result.get("path"))
                        .and_then(Value::as_str)
                        .unwrap_or("Vinyl")
                        .to_string();
                    self.igp_modal
                        .load_from_payload(title, result, ctx, preserve_links);
                } else if let Some(err) = result.get("error").and_then(Value::as_str) {
                    self.push_log(format!("[preview] {err}"));
                }
            }
            "detect_subject_mask" | "reset_subject_mask" | "save_subject_mask_edits" => {
                let resp_path = target_path.or_else(|| result.get("path").and_then(Value::as_str));
                let matches_selected = resp_path
                    .is_none_or(|p| self.gen_state.selected_image.as_deref() == Some(p));
                let matches_modal = self.subject_modal.open
                    && resp_path.is_none_or(|p| self.subject_modal.image_path == p);
                if !matches_selected && !matches_modal {
                    return;
                }
                if result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    if matches_selected {
                        let pct = (result.get("coverage").and_then(Value::as_f64).unwrap_or(0.0) * 100.0)
                            .round() as i32;
                        let m_tag = if result.get("edited").and_then(Value::as_bool).unwrap_or(false) {
                            "Edited"
                        } else if result.get("method").and_then(Value::as_str) == Some("birefnet") {
                            "BiRefNet"
                        } else if result.get("method").and_then(Value::as_str) == Some("onnx") {
                            "ONNX"
                        } else {
                            "CV"
                        };
                        self.gen_state.subject_status = format!("{m_tag} · {pct}%");
                        match result.get("overlay_data_url").and_then(Value::as_str) {
                            Some(url) if !url.is_empty() => {
                                self.img_decoder.request_data_url(
                                    ImageSlot::GenSubjectOverlay,
                                    url.to_string(),
                                    String::new(),
                                    1280,
                                );
                            }
                            _ => self.gen_state.preview_overlay_texture = None,
                        }
                    }
                    if matches_modal {
                        match result.get("mask_data_url").and_then(Value::as_str) {
                            Some(mask_url) if !mask_url.is_empty() => {
                                if !self.subject_modal.load_mask_from_data_url(mask_url) {
                                    self.subject_modal
                                        .set_error("Failed to decode subject mask image.".to_string());
                                }
                            }
                            _ => {
                                self.subject_modal
                                    .set_error("No mask data returned by backend.".to_string());
                            }
                        }
                    }
                } else {
                    let err = result
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Subject detection failed");
                    if matches_selected {
                        self.gen_state.subject_status = format!("Subject detection failed: {err}");
                    }
                    if matches_modal {
                        self.subject_modal.set_error(err.to_string());
                    }
                }
            }
            "edgesam_prepare" => {
                let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
                if ok {
                    self.subject_modal.set_sam_ready(true, None);
                } else {
                    let err = result
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("EdgeSAM unavailable")
                        .to_string();
                    self.subject_modal.set_sam_ready(false, Some(err));
                }
            }
            "edgesam_predict" => {
                let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
                if ok {
                    if let Some(url) = result.get("mask_data_url").and_then(Value::as_str) {
                        self.subject_modal.apply_sam_mask_data_url(url);
                        self.subject_modal.sam_ready = true;
                        self.subject_modal.sam_error = None;
                    } else {
                        self.subject_modal.sam_loading = false;
                    }
                } else {
                    let err = result
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("EdgeSAM prediction failed")
                        .to_string();
                    self.subject_modal.set_sam_ready(false, Some(err));
                }
            }
            "crop_image" => {
                self.crop_modal.applying = false;
                if result.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    if result.get("images").is_some() {
                        self.apply_images(result, ctx);
                    }
                    if let Some(out) = result.get("output_path").and_then(Value::as_str) {
                        self.push_log(format!("[crop] saved {out}"));
                        if self.gen_state.selected_image.as_deref() == Some(out) {
                            self.select_image(out.to_string(), ctx);
                        }
                    }
                    self.crop_modal.open = false;
                } else {
                    let msg = result
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Crop failed")
                        .to_string();
                    self.crop_modal.result_banner = Some(CropBanner::Error(msg));
                }
            }
            "crop_json" => {
                self.crop_modal.applying = false;
                if result.get("json_files").is_some() {
                    self.apply_json_files(result, ctx);
                }
                if result.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    let out_path = result
                        .get("output_path")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let name = result
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("cropped.json");
                    let w = result.get("width").and_then(Value::as_u64).unwrap_or(0);
                    let h = result.get("height").and_then(Value::as_u64).unwrap_or(0);
                    let after = result.get("after_layers").and_then(Value::as_u64).unwrap_or(0);
                    let before = result.get("before_layers").and_then(Value::as_u64).unwrap_or(0);
                    let removed = result.get("removed_layers").and_then(Value::as_u64).unwrap_or(0);
                    let bg_layers = result.get("background_layers").and_then(Value::as_u64).unwrap_or(0);
                    let mask_layers = result.get("boundary_mask_layers").and_then(Value::as_u64).unwrap_or(0);
                    let total_fh6 = result.get("total_fh6_layers").and_then(Value::as_u64).unwrap_or(0);
                    let recommended_template = result
                        .get("recommended_template")
                        .and_then(Value::as_u64)
                        .map(|v| v as u32);
                    let tmpl_label = match recommended_template {
                        Some(t) => format!("{t} layers"),
                        None => "> 3000 layers (exceeds single FH6 vinyl group limit!)".to_string(),
                    };
                    let bg_note = if bg_layers > 0 {
                        format!("+{bg_layers} bg, ")
                    } else {
                        String::new()
                    };
                    self.crop_modal.result_banner = Some(CropBanner::OkJson {
                        output_path: out_path.clone(),
                        title: format!("Cropped JSON saved: {name} ({w}×{h})"),
                        details: format!(
                            "Final drawable layers: {after} (was {before}, removed {removed})  •  Total FH6 layers ({bg_note}+{mask_layers} boundary masks): {total_fh6}  •  Recommended template: {tmpl_label}"
                        ),
                        recommended_template,
                    });
                    if !out_path.is_empty() {
                        self.push_log(format!("[crop] saved {out_path}"));
                    }
                } else {
                    let msg = result
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Crop failed")
                        .to_string();
                    self.crop_modal.result_banner = Some(CropBanner::Error(msg));
                }
            }
            "region_start_first_pass" | "region_start_pass" => {
                if !result.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    let msg = result.get("error").and_then(Value::as_str).unwrap_or("Region pass failed");
                    self.push_log(format!("[region] {msg}"));
                    self.release_busy(method, msg);
                }
            }
            "start_full_shape_export" => {
                if !result.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    let msg = if result.get("cancelled").and_then(Value::as_bool).unwrap_or(false) {
                        "Export cancelled."
                    } else {
                        result.get("error").and_then(Value::as_str).unwrap_or("Export failed")
                    };
                    self.push_log(format!("[export] {msg}"));
                    self.release_busy(method, msg);
                }
            }
            "start_import" | "start_auto_locate" | "export_full_shape_report" | "region_save_result_json" => {
                if !result.get("ok").and_then(Value::as_bool).unwrap_or(true)
                    && !result.get("cancelled").and_then(Value::as_bool).unwrap_or(false)
                {
                    if let Some(err) = result.get("error").and_then(Value::as_str) {
                        self.push_log(format!("[{method}] {err}"));
                    }
                } else if method == "export_full_shape_report" {
                    if let Some(p) = result.get("path").and_then(Value::as_str) {
                        self.push_log(format!("[export] report saved to {p}"));
                    }
                }
            }
            "region_set_image" => {
                if result.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    if let Some(p) = result.get("path").and_then(Value::as_str) {
                        self.region_state.image_path = p.to_string();
                        self.region_state.checkpoints.clear();
                        self.region_state.first_pass_done = result
                            .get("state")
                            .and_then(|s| s.get("is_first_pass_done"))
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        self.region_state.status = format!("Loaded {}", Path::new(p).file_name().and_then(|s| s.to_str()).unwrap_or(p));
                        if let Some((tex, orig)) = image_util::load_texture_from_path(ctx, "region_img_tex", Path::new(p), 1200) {
                            self.region_state.texture = Some(tex);
                            self.region_state.image_size = orig;
                        }
                    }
                } else if let Some(err) = result.get("error").and_then(Value::as_str) {
                    self.region_state.status = err.to_string();
                    self.push_log(format!("[region] {err}"));
                }
            }
            "region_restore_checkpoint" => {
                self.apply_region_state(result, ctx);
            }
            "text_get_bootstrap" => self.text_state.apply_bootstrap(result),
            "text_discover_fonts" => {
                if let Some(arr) = result.get("fonts").and_then(Value::as_array) {
                    self.text_state.apply_fonts_array(arr);
                }
            }
            "text_check_coverage" => {
                let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
                let msg = result.get("message").and_then(Value::as_str).unwrap_or("");
                self.text_state.coverage_ok = ok;
                self.text_state.coverage_info = if !msg.is_empty() {
                    msg.to_string()
                } else if ok {
                    "All glyphs covered by selected font.".to_string()
                } else {
                    let missing = result.get("missing").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
                    format!("{missing} missing glyph(s) in selected font.")
                };
            }
            "text_render_font_preview" => {
                if let Some(url) = result.get("data_url").and_then(Value::as_str) {
                    if let Some(bytes) = image_util::decode_data_url(url) {
                        if let Some((tex, _)) = image_util::load_texture_from_bytes(ctx, "text_preview_tex", &bytes, 1024) {
                            self.text_state.preview_texture = Some(tex);
                        }
                    }
                }
            }
            "text_estimate_layers" => {
                self.text_state.estimated_layers = result
                    .get("total")
                    .or_else(|| result.get("drawable"))
                    .or_else(|| result.get("estimated_layers"))
                    .or_else(|| result.get("layers"))
                    .and_then(Value::as_u64);
                if !result.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    if let Some(m) = result.get("message").and_then(Value::as_str) {
                        self.text_state.coverage_ok = false;
                        self.text_state.coverage_info = m.to_string();
                    }
                }
            }
            "text_random_benchmark" => {
                if let Some(s) = result.get("text").and_then(Value::as_str) {
                    self.text_state.text = s.to_string();
                }
            }
            "text_generate_typed" => {
                // The worker thread reports completion via `text_json_done`; only a refused
                // start releases the busy flag here.
                if !result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    self.text_state.generating = false;
                    if let Some(err) = result.get("error").and_then(Value::as_str) {
                        self.push_log(format!("[text] {err}"));
                    }
                }
            }
            "save_drawing_png" => {
                if result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    if let Some(p) = result.get("path").and_then(Value::as_str) {
                        self.push_log(format!("[draw] saved {p}"));
                        if result.get("add_to_generate").and_then(Value::as_bool) == Some(true)
                            && result.get("images").is_none()
                        {
                            self.call("add_image_paths", json!([[p]]));
                        }
                    }
                    if result.get("images").is_some() {
                        self.apply_images(result, ctx);
                    }
                }
            }
            "save_custom_preset" | "import_preset_file" => {
                if let Some(arr) = result.get("settings").and_then(Value::as_array) {
                    self.apply_settings_array(arr, result.get("selected_profile_label").and_then(Value::as_str));
                }
            }
            _ => {}
        }
    }

    fn handle_event(&mut self, event: &str, payload: &Value, ctx: &egui::Context) {
        match event {
            "log" => {
                if let Some(line) = payload.get("line").and_then(Value::as_str) {
                    self.push_log(line.to_string());
                }
            }
            "progress" => {
                if let Some(pct) = payload.get("percent").and_then(Value::as_f64) {
                    self.progress_pct = (pct as f32).clamp(0.0, 100.0);
                }
                if let Some(txt) = payload.get("text").and_then(Value::as_str) {
                    self.progress_text = txt.to_string();
                }
            }
            "status" => {
                if let Some(label) = payload.get("label").and_then(Value::as_str) {
                    self.status_text = label.to_string();
                }
                if let Some(state) = payload.get("state").and_then(Value::as_str) {
                    self.status_state = state.to_string();
                }
                if let Some(running) = payload.get("generation_running").and_then(Value::as_bool) {
                    let was_running = self.generation_running;
                    if running && !was_running {
                        self.gen_state.paused_preview_json = None;
                        self.gen_state.preview_vinyl = None;
                        self.gen_state.preview_vinyl_for = None;
                        self.gen_state.preview_vinyl_mtime = None;
                    }
                    self.generation_running = running;
                    if !running {
                        self.generation_paused = false;
                        self.gen_state.paused_preview_json = None;
                    }
                    if !running && was_running {
                        self.maybe_load_gen_preview_vinyl();
                    }
                }
                if let Some(paused) = payload.get("generation_paused").and_then(Value::as_bool) {
                    let was_paused = self.generation_paused;
                    self.generation_paused = paused && self.generation_running;
                    if was_paused && !self.generation_paused && self.generation_running {
                        self.gen_state.paused_preview_json = None;
                        self.gen_state.preview_vinyl = None;
                        self.gen_state.preview_vinyl_for = None;
                        self.gen_state.preview_vinyl_mtime = None;
                    }
                }
            }
            "images_updated" => self.apply_images(payload, ctx),
            "json_files_updated" | "outputs_updated" => self.apply_json_files(payload, ctx),
            "gpu_devices_updated" => self.apply_gpu_devices(payload),
            "processes_updated" => {
                if let Some(arr) = payload.get("processes").and_then(Value::as_array) {
                    self.processes = arr
                        .iter()
                        .filter_map(|p| p.get("label").and_then(Value::as_str).map(str::to_string))
                        .collect();
                    if self.selected_process_idx >= self.processes.len() {
                        self.selected_process_idx = 0;
                    }
                }
            }
            "paused_json_updated" => {
                if let Some(path) = payload.get("path").and_then(Value::as_str) {
                    if self.generation_running {
                        self.generation_paused = true;
                        self.gen_state.paused_preview_json = Some(path.to_string());
                        self.gen_state.showing_live_preview = true;
                        self.maybe_load_gen_preview_vinyl();
                    }
                }
            }
            "preview_updated" => {
                let label = payload
                    .get("path")
                    .and_then(Value::as_str)
                    .and_then(|s| Path::new(s).file_name().and_then(|n| n.to_str()))
                    .unwrap_or("")
                    .to_string();
                if let Some(url) = payload.get("data_url").and_then(Value::as_str) {
                    self.img_decoder.request_data_url(
                        ImageSlot::GenLivePreview,
                        url.to_string(),
                        label,
                        1024,
                    );
                } else if let Some(path) = payload.get("path").and_then(Value::as_str) {
                    self.img_decoder
                        .request_path(ImageSlot::GenLivePreview, Path::new(path), 1920);
                }
            }
            "region_preview" => {
                if let Some(url) = payload.get("data_url").and_then(Value::as_str) {
                    if let Some(bytes) = image_util::decode_data_url(url) {
                        if let Some((tex, _)) = image_util::load_texture_from_bytes(ctx, "region_preview_tex", &bytes, 1200) {
                            self.region_state.texture = Some(tex);
                        }
                    }
                } else if let Some(path) = payload.get("path").and_then(Value::as_str) {
                    self.img_decoder
                        .request_path(ImageSlot::RegionImage, Path::new(path), 1200);
                }
            }
            "region_state" => {
                self.apply_region_state(payload, ctx);
            }
            "region_done" => {
                self.region_state.running = false;
                self.apply_region_state(payload, ctx);
            }
            "text_fonts_ready" => {
                if let Some(arr) = payload.get("fonts").and_then(Value::as_array) {
                    self.text_state.apply_fonts_array(arr);
                }
            }
            "text_json_done" => {
                self.text_state.generating = false;
                if payload.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    if let Some(p) = payload.get("path").and_then(Value::as_str) {
                        self.text_state.last_output_json = p.to_string();
                        self.push_log(format!("[text] generated {p}"));
                    }
                    if let Some(url) = payload.get("preview_data_url").and_then(Value::as_str) {
                        if !url.is_empty() {
                            self.img_decoder.request_data_url(
                                ImageSlot::TextPreview,
                                url.to_string(),
                                String::new(),
                                1024,
                            );
                        }
                    }
                } else if let Some(err) = payload.get("error").and_then(Value::as_str) {
                    self.push_log(format!("[text] failed: {err}"));
                }
            }
            "auto_locate_done" => {
                if payload.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    if let Some(a) = payload.get("count_address").and_then(Value::as_str) {
                        self.import_state.count_address = a.to_string();
                    }
                    if let Some(a) = payload.get("table_address").and_then(Value::as_str) {
                        self.import_state.table_address = a.to_string();
                    }
                    self.import_state.show_advanced = true;
                } else if let Some(err) = payload.get("error").and_then(Value::as_str) {
                    self.push_log(format!("[auto-locate] {err}"));
                }
            }
            "export_done" => {
                self.export_state.exporting = false;
                if payload.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    if let Some(p) = payload.get("path").and_then(Value::as_str) {
                        self.export_state.last_exported_path = p.to_string();
                        self.export_state.last_shape_count = payload
                            .get("count")
                            .or_else(|| payload.get("shape_count"))
                            .and_then(Value::as_u64);
                        self.export_state.notes = match self.export_state.last_shape_count {
                            Some(c) => format!("Exported {c} shapes."),
                            None => "Export finished.".to_string(),
                        };
                        self.request_json_preview(ImageSlot::ExportPreview, p, 1024);
                    }
                } else {
                    let err = payload
                        .get("error")
                        .or_else(|| payload.get("message"))
                        .and_then(Value::as_str)
                        .unwrap_or("Export failed");
                    self.export_state.notes = err.to_string();
                    self.push_log(format!("[export] {err}"));
                }
            }
            "update_status" => self.update_modal.apply_state(payload),
            _ => {}
        }
    }

    fn apply_region_state(&mut self, val: &Value, ctx: &egui::Context) {
        let st = val.get("state").unwrap_or(val);
        if let Some(arr) = st
            .get("checkpoints")
            .and_then(Value::as_array)
            .or_else(|| val.get("checkpoints").and_then(Value::as_array))
        {
            self.region_state.checkpoints = arr
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let label = if let Some(l) = item
                        .get("label")
                        .or_else(|| item.get("name"))
                        .and_then(Value::as_str)
                    {
                        l.to_string()
                    } else {
                        let pass = item.get("pass_num").and_then(Value::as_u64).unwrap_or(i as u64);
                        let attempt = item.get("attempt").and_then(Value::as_u64).unwrap_or(1);
                        let layers = item.get("layers").and_then(Value::as_u64).unwrap_or(0);
                        format!("Pass {pass} (try {attempt}) · {layers} L")
                    };
                    RegionCheckpoint {
                        index: item.get("index").and_then(Value::as_u64).unwrap_or(i as u64) as usize,
                        label,
                    }
                })
                .collect();
        }
        if let Some(done) = st.get("is_first_pass_done").and_then(Value::as_bool) {
            self.region_state.first_pass_done = done;
        }
        if let Some(url) = val.get("preview_data_url").and_then(Value::as_str) {
            if let Some(bytes) = image_util::decode_data_url(url) {
                if let Some((tex, _)) = image_util::load_texture_from_bytes(ctx, "region_preview_tex", &bytes, 1200) {
                    self.region_state.texture = Some(tex);
                }
            }
        }
        if let Some(err) = val
            .get("error")
            .and_then(Value::as_str)
            .filter(|e| !e.is_empty())
        {
            self.region_state.status = err.to_string();
        } else if let Some(msg) = val.get("message").and_then(Value::as_str) {
            self.region_state.status = msg.to_string();
        } else if let (Some(used), Some(total)) = (
            st.get("used_layers").and_then(Value::as_u64),
            st.get("total_budget").and_then(Value::as_u64),
        ) {
            if total > 0 {
                self.region_state.status = format!("{used} / {total} layers used");
            }
        }
    }

    fn apply_initial_state(&mut self, state: &Value, ctx: &egui::Context) {
        if let Some(v) = state.get("version").and_then(Value::as_str) {
            self.version = v.to_string();
        }
        self.is_admin = state.get("is_admin").and_then(Value::as_bool).unwrap_or(false);
        if let Some(url) = state.get("release_url").and_then(Value::as_str) {
            self.release_url = url.to_string();
        }
        self.generator_available = state
            .get("generator_available")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if let Some(be) = state.get("generator_backend").and_then(Value::as_str) {
            self.backend_pref = be.to_string();
        }
        if let Some(avail) = state.get("cuda_available").and_then(Value::as_bool) {
            self.cuda_available = avail;
        }
        let next_running = state
            .get("generation_running")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if next_running && !self.generation_running {
            self.gen_state.preview_vinyl = None;
            self.gen_state.preview_vinyl_for = None;
            self.gen_state.preview_vinyl_mtime = None;
        }
        self.generation_running = next_running;
        self.generation_paused = next_running
            && state
                .get("generation_paused")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        self.gen_state.parallel_jobs = state
            .get("parallel_jobs")
            .and_then(Value::as_u64)
            .unwrap_or(1) as usize;
        self.gen_state.max_parallel_jobs = state
            .get("max_parallel_jobs")
            .and_then(Value::as_u64)
            .unwrap_or(4) as usize;
        self.gen_state.selected_gpu_key = state
            .get("selected_gpu_key")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.gen_state.subject_focus_enabled = state
            .get("subject_focus_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.gen_state.subject_detail_mode =
            if state.get("subject_detail_mode").and_then(Value::as_str) == Some("manual") {
                SubjectDetailMode::Manual
            } else {
                SubjectDetailMode::Auto
            };

        if let Some(arr) = state.get("settings").and_then(Value::as_array) {
            self.apply_settings_array(arr, state.get("selected_profile_label").and_then(Value::as_str));
        }
        if let Some(arr) = state.get("game_profiles").and_then(Value::as_array) {
            self.import_state.game_profiles = arr
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
        }
        if let Some(g) = state.get("selected_game").and_then(Value::as_str) {
            self.import_state.selected_game = g.to_string();
        }
        if let Some(theme_name) = state.get("ui_theme").and_then(Value::as_str) {
            self.oled_mode = theme_name == "oled";
            self.theme = if self.oled_mode {
                Theme::oled_black()
            } else {
                Theme::smoked_charcoal()
            };
            self.theme.apply_to_ctx(ctx);
        }
        if let Some(us) = state.get("update_state") {
            self.update_modal.apply_state(us);
        }
        self.apply_gpu_devices(state);
        self.apply_images(state, ctx);
        self.apply_json_files(state, ctx);
        if let Some(arr) = state.get("logs").and_then(Value::as_array) {
            for l in arr {
                if let Some(s) = l.as_str() {
                    self.push_log(s.to_string());
                }
            }
        }
    }

    fn apply_settings_array(&mut self, arr: &[Value], selected_label: Option<&str>) {
        self.gen_state.settings = arr
            .iter()
            .filter_map(|s| {
                let label = s.get("label")?.as_str()?.to_string();
                let description = s
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let mut values = HashMap::new();
                if let Some(obj) = s.get("values").and_then(Value::as_object) {
                    for (k, v) in obj {
                        let val_str = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
                        values.insert(k.clone(), val_str);
                    }
                }
                Some(SettingProfile {
                    label,
                    description,
                    values,
                })
            })
            .collect();
        if let Some(sel) = selected_label {
            if let Some(idx) = self.gen_state.settings.iter().position(|p| p.label == sel) {
                self.gen_state.selected_profile_idx = idx;
            }
        }
        self.gen_state.selected_profile_idx = self
            .gen_state
            .selected_profile_idx
            .min(self.gen_state.settings.len().saturating_sub(1));
        self.gen_state.sync_custom_from_profile();
    }

    fn apply_images(&mut self, val: &Value, ctx: &egui::Context) {
        if let Some(arr) = val.get("images").and_then(Value::as_array) {
            self.gen_state.images = arr
                .iter()
                .filter_map(|i| {
                    Some(ImageEntry {
                        path: i.get("path")?.as_str()?.to_string(),
                        name: i.get("name")?.as_str()?.to_string(),
                    })
                })
                .collect();
            if let Some(sel) = self.gen_state.selected_image.clone() {
                if !self.gen_state.images.iter().any(|i| i.path == sel) {
                    self.gen_state.selected_image = None;
                    self.gen_state.preview_texture = None;
                    self.gen_state.preview_overlay_texture = None;
                    self.gen_state.preview_label.clear();
                    self.gen_state.subject_status = "Select an image to detect subject".to_string();
                }
            }
            if self.gen_state.selected_image.is_none() {
                if let Some(first) = self.gen_state.images.first() {
                    let p = first.path.clone();
                    self.select_image(p, ctx);
                }
            }
        }
    }

    fn maybe_load_gen_preview_vinyl(&mut self) {
        if !self.gen_state.showing_live_preview {
            return;
        }
        let target_path = if self.generation_running {
            if !self.generation_paused {
                return;
            }
            self.gen_state.paused_preview_json.clone()
        } else {
            self.gen_state.last_generated_json.clone()
        };
        let Some(p_str) = target_path else {
            return;
        };
        let mtime = std::fs::metadata(&p_str).and_then(|m| m.modified()).ok();
        let needs_vinyl_reload = self.gen_state.preview_vinyl_for.as_deref() != Some(p_str.as_str())
            || self.gen_state.preview_vinyl.is_none()
            || (mtime.is_some() && mtime != self.gen_state.preview_vinyl_mtime);
        if needs_vinyl_reload {
            self.gen_state.preview_vinyl_for = Some(p_str.clone());
            self.gen_state.preview_vinyl_mtime = mtime;
            self.img_decoder.request_vinyl_file(
                ImageSlot::GenPreviewVinyl,
                Path::new(&p_str),
                256,
            );
        }
    }

    fn apply_json_files(&mut self, val: &Value, _ctx: &egui::Context) {
        if let Some(outs) = val.get("outputs").and_then(Value::as_array) {
            for item in outs {
                if let Some(p) = item.get("path").and_then(Value::as_str) {
                    if !self.import_state.json_files.iter().any(|j| j.path == p) {
                        let name = Path::new(p)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(p)
                            .to_string();
                        self.import_state.json_files.push(JsonEntry {
                            path: p.to_string(),
                            name,
                        });
                    }
                }
            }
            if let Some(last) = outs.last() {
                if let Some(p) = last.get("path").and_then(Value::as_str) {
                    self.gen_state.last_generated_json = Some(p.to_string());
                    if val.get("show_preview").and_then(Value::as_bool) == Some(true) {
                        self.gen_state.showing_live_preview = true;
                    }
                    self.maybe_load_gen_preview_vinyl();
                }
            }
            if self.import_state.selected_json.is_none() {
                if let Some(last) = self.import_state.json_files.last() {
                    let p = last.path.clone();
                    self.import_state.selected_json = Some(p.clone());
                    self.import_state.preview_label = last.name.clone();
                    self.import_state.preview_texture = None;
                    self.import_state.preview_vinyl = None;
                    self.request_json_preview(ImageSlot::ImportPreview, &p, 1280);
                }
            }
        }
        if let Some(arr) = val.get("json_files").and_then(Value::as_array) {
            self.import_state.json_files = arr
                .iter()
                .filter_map(|i| {
                    Some(JsonEntry {
                        path: i.get("path")?.as_str()?.to_string(),
                        name: i.get("name")?.as_str()?.to_string(),
                    })
                })
                .collect();
            if let Some(sel) = self.import_state.selected_json.clone() {
                if !self.import_state.json_files.iter().any(|j| j.path == sel) {
                    self.import_state.selected_json = None;
                    self.import_state.preview_texture = None;
                    self.import_state.preview_vinyl = None;
                    self.import_state.preview_requested_for = None;
                    self.import_state.preview_label.clear();
                }
            }
            if self.gen_state.last_generated_json.is_none() {
                if let Some(last) = self.import_state.json_files.last() {
                    self.gen_state.last_generated_json = Some(last.path.clone());
                }
            }
            if self.import_state.selected_json.is_none() {
                if let Some(first) = self.import_state.json_files.first() {
                    let p = first.path.clone();
                    self.import_state.selected_json = Some(p.clone());
                    self.import_state.preview_label = first.name.clone();
                    self.import_state.preview_texture = None;
                    self.import_state.preview_vinyl = None;
                    self.request_json_preview(ImageSlot::ImportPreview, &p, 1280);
                }
            } else if let Some(sel) = self.import_state.selected_json.clone() {
                if self.import_state.preview_texture.is_none()
                    && self.import_state.preview_requested_for.as_deref() != Some(sel.as_str())
                {
                    self.request_json_preview(ImageSlot::ImportPreview, &sel, 1280);
                }
            }
        }
    }

    fn drain_decoded_images(&mut self, ctx: &egui::Context) {
        while let Some(outcome) = self.img_decoder.try_recv() {
            match outcome {
                DecodeOutcome::FallbackJsonRpc { slot, path, gen } => {
                    if slot == ImageSlot::GenPreviewVinyl {
                        continue;
                    }
                    if self.img_decoder.is_latest(slot, gen) {
                        self.call_preview(slot, "json", &path, false);
                    }
                }
                DecodeOutcome::Ready(dec) => {
                    if !self.img_decoder.is_latest(dec.slot, dec.gen) {
                        continue;
                    }
                    let opts = egui::TextureOptions::LINEAR;
                    match dec.slot {
                        ImageSlot::GenSource => {
                            self.gen_state.preview_texture =
                                Some(ctx.load_texture("gen_src_preview", dec.color_image, opts));
                            self.gen_state.preview_vinyl = None;
                            self.gen_state.preview_vinyl_for = None;
                            self.gen_state.preview_vinyl_mtime = None;
                            self.gen_state.showing_live_preview = false;
                            if !dec.label.is_empty() {
                                self.gen_state.preview_label = dec.label;
                            }
                        }
                        ImageSlot::GenLivePreview => {
                            self.gen_state.preview_texture =
                                Some(ctx.load_texture("gen_live_preview", dec.color_image, opts));
                            self.gen_state.showing_live_preview = true;
                            if !dec.label.is_empty() {
                                self.gen_state.preview_label = dec.label;
                            }
                            if !self.generation_running {
                                self.maybe_load_gen_preview_vinyl();
                            }
                        }
                        ImageSlot::GenPreviewVinyl => {
                            if self.generation_running && !self.generation_paused {
                                continue;
                            }
                            if let Some(v) = dec.parsed_vinyl {
                                self.gen_state.preview_vinyl = Some(v);
                                if let Some(p) = &self.gen_state.preview_vinyl_for {
                                    if let Some(name) = Path::new(p).file_name().and_then(|n| n.to_str()) {
                                        self.gen_state.preview_label = name.to_string();
                                    }
                                }
                            }
                        }
                        ImageSlot::GenSubjectOverlay => {
                            self.gen_state.preview_overlay_texture =
                                Some(ctx.load_texture("subj_preview_overlay", dec.color_image, opts));
                            if !self.generation_running && self.gen_state.preview_vinyl.is_none() {
                                self.gen_state.showing_live_preview = false;
                            }
                        }
                        ImageSlot::ImportPreview => {
                            let tex = ctx.load_texture("imp_preview_tex", dec.color_image, opts);
                            self.import_state.preview_texture = Some(tex);
                            self.import_state.preview_vinyl = dec.parsed_vinyl;
                        }
                        ImageSlot::CropJsonPreview => {
                            if self.crop_modal.open && self.crop_modal.kind == crate::modals::crop::CropKind::Json {
                                let tex = ctx.load_texture("crop_json_tex", dec.color_image, opts);
                                self.crop_modal.texture = Some(tex);
                                // Raster fallback previews are downscaled: keep the true canvas size.
                                let is_canonical = dec.parsed_vinyl.is_some();
                                self.crop_modal.vinyl = dec.parsed_vinyl;
                                if is_canonical {
                                    self.crop_modal.orig_w = dec.orig_size[0].max(1);
                                    self.crop_modal.orig_h = dec.orig_size[1].max(1);
                                }
                                self.crop_modal.sync_texts_from_norm();
                                self.crop_modal.loading = false;
                            }
                        }
                        ImageSlot::ExportPreview => {
                            self.export_state.preview_texture =
                                Some(ctx.load_texture("exp_preview_tex", dec.color_image, opts));
                        }
                        ImageSlot::RegionImage => {
                            self.region_state.image_size = dec.orig_size;
                            self.region_state.texture =
                                Some(ctx.load_texture("region_preview_tex", dec.color_image, opts));
                        }
                        ImageSlot::TextPreview => {
                            self.text_state.preview_texture =
                                Some(ctx.load_texture("text_preview_tex", dec.color_image, opts));
                        }
                        ImageSlot::IgpRaster => {
                            self.igp_modal.raster_texture =
                                Some(ctx.load_texture("igp_raster_tex", dec.color_image, opts));
                            self.igp_modal.rendering = false;
                        }
                    }
                }
            }
        }
    }

    fn select_image(&mut self, path: String, ctx: &egui::Context) {
        self.gen_state.selected_image = Some(path.clone());
        self.gen_state.preview_overlay_texture = None;
        self.gen_state.preview_vinyl = None;
        self.gen_state.preview_vinyl_for = None;
        self.gen_state.preview_vinyl_mtime = None;
        self.gen_state.showing_live_preview = false;
        self.gen_state.subject_status = if self.gen_state.subject_focus_enabled {
            "Detecting subject...".to_string()
        } else {
            "Subject focus off".to_string()
        };
        let p = Path::new(&path);
        if let Some((img, _orig, label)) =
            self.img_decoder.request_path(ImageSlot::GenSource, p, 1280)
        {
            self.gen_state.preview_texture = Some(ctx.load_texture(
                "gen_src_preview",
                img,
                egui::TextureOptions::LINEAR,
            ));
            self.gen_state.preview_label = label;
        } else {
            self.gen_state.preview_label = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
        }
        if self.gen_state.subject_focus_enabled {
            self.call("detect_subject_mask", json!([path, false]));
        }
    }

    fn apply_gpu_devices(&mut self, val: &Value) {
        let key_field = if val.get("gpu_devices").is_some() {
            "gpu_devices"
        } else {
            "devices"
        };
        if let Some(arr) = val.get(key_field).and_then(Value::as_array) {
            self.gen_state.gpu_devices = arr
                .iter()
                .filter_map(|d| {
                    Some(GpuDevice {
                        key: d.get("key")?.as_str()?.to_string(),
                        label: d.get("label")?.as_str()?.to_string(),
                    })
                })
                .collect();
        }
    }

    fn push_log(&mut self, line: String) {
        const MAX_LOG_LINES: usize = 5000;
        let trimmed = line.trim();
        if trimmed == "Backend: CUDA" || trimmed.ends_with("Backend: CUDA") {
            self.active_backend = Some("CUDA GPU".to_string());
        } else if trimmed == "Backend: OpenCL" || trimmed.ends_with("Backend: OpenCL") {
            self.active_backend = Some("OpenCL GPU".to_string());
        }
        self.logs.push(line);
        if self.logs.len() > MAX_LOG_LINES {
            let drop_n = self.logs.len() - MAX_LOG_LINES;
            self.logs.drain(0..drop_n);
        }
    }

    #[allow(dead_code)]
    fn add_local_images(&mut self, paths: Vec<String>, ctx: &egui::Context) {
        for p in paths {
            if self.gen_state.images.iter().any(|i| i.path == p) {
                continue;
            }
            let name = Path::new(&p)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&p)
                .to_string();
            self.gen_state.images.push(ImageEntry { path: p, name });
        }
        if self.gen_state.selected_image.is_none() {
            if let Some(first) = self.gen_state.images.first() {
                let p = first.path.clone();
                self.select_image(p, ctx);
            }
        }
    }

    fn select_import_json(&mut self, p: String) {
        self.import_state.selected_json = Some(p.clone());
        self.import_state.preview_texture = None;
        self.import_state.preview_vinyl = None;
        self.import_state.preview_label = Path::new(&p)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        self.request_json_preview(ImageSlot::ImportPreview, &p, 1280);
    }

    fn refresh_processes_now(&mut self) {
        self.call("refresh_processes", json!([]));
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let (images, jsons): (Vec<String>, Vec<String>) = ctx.input(|i| {
            let mut imgs = Vec::new();
            let mut js = Vec::new();
            for f in &i.raw.dropped_files {
                if let Some(p) = &f.path {
                    if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                        match ext.to_ascii_lowercase().as_str() {
                            "png" | "jpg" | "jpeg" | "bmp" => {
                                imgs.push(p.to_string_lossy().to_string())
                            }
                            "json" => js.push(p.to_string_lossy().to_string()),
                            _ => {}
                        }
                    }
                }
            }
            (imgs, js)
        });
        if !images.is_empty() {
            if self.active_tab == ActiveTab::Region {
                if let Some(first) = images.first() {
                    self.call("region_set_image", json!([first]));
                    if let Some((tex, orig)) =
                        image_util::load_texture_from_path(ctx, "region_img_tex", Path::new(first), 1200)
                    {
                        self.region_state.image_path = first.clone();
                        self.region_state.texture = Some(tex);
                        self.region_state.image_size = orig;
                        self.region_state.checkpoints.clear();
                        self.region_state.polygon.clear();
                        self.region_state.closed = false;
                    }
                }
            } else {
                self.call("add_image_paths", json!([images]));
            }
        }
        if !jsons.is_empty() {
            self.call("add_json_paths", json!([jsons]));
            self.active_tab = ActiveTab::Import;
        }
    }

    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();

        let tabs_full = [
            (ActiveTab::Generate, "Generate JSON"),
            (ActiveTab::Import, "Import"),
            (ActiveTab::Region, "Region Paint"),
            (ActiveTab::Draw, "Draw"),
            (ActiveTab::Text, "Text"),
            (ActiveTab::Export, "Export"),
            (ActiveTab::Tutorial, "Tutorial"),
        ];
        let tabs_compact = [
            (ActiveTab::Generate, "Generate"),
            (ActiveTab::Import, "Import"),
            (ActiveTab::Region, "Region"),
            (ActiveTab::Draw, "Draw"),
            (ActiveTab::Text, "Text"),
            (ActiveTab::Export, "Export"),
            (ActiveTab::Tutorial, "Tutorial"),
        ];

        // Estimate right pills & left brand widths so we can pick the exact layout tier
        // with zero overlap at any window width.
        let proc_text = self
            .processes
            .get(self.selected_process_idx)
            .cloned()
            .unwrap_or_else(|| "No game".to_string());
        let pill_font = semibold_font(11.8);
        let updates_w = ui
            .painter()
            .layout_no_wrap("Updates".to_string(), pill_font.clone(), self.theme.text_primary)
            .size()
            .x
            + 24.0
            + if self.update_modal.has_update { 13.0 } else { 0.0 };
        let proc_w = ui
            .painter()
            .layout_no_wrap(proc_text.clone(), pill_font, self.theme.text_primary)
            .size()
            .x
            + 37.0;
        let right_est_w = updates_w + 8.0 + proc_w;

        let brand_font = semibold_font(13.5);
        let title_w = ui
            .painter()
            .layout_no_wrap(
                "Decal Lab".to_string(),
                brand_font,
                self.theme.text_primary,
            )
            .size()
            .x;
        let ver_w = ui
            .painter()
            .layout_no_wrap(
                self.version.clone(),
                egui::FontId::monospace(11.0),
                self.theme.text_muted,
            )
            .size()
            .x
            + 8.0;
        let brand_full_w = 28.0 + 8.0 + title_w + ver_w;
        let brand_compact_w = 28.0 + 8.0 + title_w;

        let dock_full_w = widgets::nav_dock_width_padded(ui, &tabs_full, 18.0);
        let dock_compact_w = widgets::nav_dock_width_padded(ui, &tabs_compact, 12.0);
        let gap = 16.0;

        let fits_single_full = brand_full_w + gap + dock_full_w + gap + right_est_w <= total_w;
        let fits_single_compact =
            !fits_single_full && (brand_compact_w + gap + dock_compact_w + gap + right_est_w <= total_w);
        let two_row = !fits_single_full && !fits_single_compact;
        let show_version = fits_single_full || (two_row && brand_full_w + gap + right_est_w <= total_w);

        let bar_rect = egui::Rect::from_min_size(
            ui.cursor().min,
            egui::vec2(total_w, TOP_BAR_HEIGHT),
        );
        ui.allocate_exact_size(bar_rect.size(), egui::Sense::hover());

        // Track actual bounds of left brand and right controls to guarantee zero overlap
        let left_end_x = ui
            .allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    let (logo_rect, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        logo_rect,
                        CornerRadius::same(8),
                        self.theme.btn_bg,
                    );
                    ui.painter().rect_stroke(
                        logo_rect,
                        CornerRadius::same(8),
                        self.theme.border_stroke(),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(tex) = &self.icon_texture {
                        ui.painter().image(
                            tex.id(),
                            logo_rect.shrink(4.0),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                    ui.label(
                        RichText::new("Decal Lab")
                            .font(semibold_font(13.5))
                            .color(self.theme.text_primary),
                    );
                    if show_version {
                        ui.label(
                            RichText::new(&self.version)
                                .monospace()
                                .size(11.0)
                                .color(self.theme.text_muted),
                        );
                    }
                    ui.min_rect().right()
                },
            )
            .inner;

        let right_start_x = ui
            .allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    if widgets::pill_button(
                        ui,
                        &self.theme,
                        if self.update_modal.has_update {
                            Some(self.theme.amber)
                        } else {
                            None
                        },
                        "Updates",
                        self.update_modal.has_update,
                    )
                    .clicked()
                    {
                        self.update_modal.open = true;
                    }

                    let has_proc = !self.processes.is_empty();
                    let resp = widgets::pill_button(
                        ui,
                        &self.theme,
                        Some(if has_proc {
                            self.theme.emerald
                        } else {
                            self.theme.text_muted
                        }),
                        &proc_text,
                        false,
                    );
                    let popup_id = ui.make_persistent_id("proc_pill_popup");
                    if resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        popup_id,
                        &resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(240.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Game process").strong());
                                if widgets::small_button(ui, &self.theme, "Refresh", true).clicked()
                                {
                                    self.refresh_processes_now();
                                }
                            });
                            if self.processes.is_empty() {
                                ui.label(
                                    RichText::new("No Forza process running")
                                        .small()
                                        .color(self.theme.text_muted),
                                );
                            } else {
                                for (i, label) in self.processes.iter().enumerate() {
                                    if ui
                                        .selectable_label(self.selected_process_idx == i, label)
                                        .clicked()
                                    {
                                        self.selected_process_idx = i;
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                }
                            }
                        },
                    );
                    ui.min_rect().left()
                },
            )
            .inner;

        if !two_row {
            let (tabs, dock_w, pad_x) = if fits_single_full {
                (&tabs_full, dock_full_w, 18.0)
            } else {
                (&tabs_compact, dock_compact_w, 12.0)
            };
            let min_x = left_end_x + 12.0;
            let max_x = (right_start_x - 12.0 - dock_w).max(min_x);
            let ideal_x = bar_rect.center().x - dock_w * 0.5;
            let dock_x = ideal_x.clamp(min_x, max_x);
            let dock_rect = egui::Rect::from_min_size(
                egui::pos2(dock_x, bar_rect.top()),
                egui::vec2(dock_w + 8.0, bar_rect.height()),
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(dock_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    widgets::nav_dock_with_pad(ui, &self.theme, tabs, &mut self.active_tab, pad_x);
                },
            );
        } else {
            // Narrow window: clean second row for the navigation capsule (scrollable if ultra-narrow)
            ui.add_space(4.0);
            let use_pad = if dock_compact_w <= total_w { 12.0 } else { 10.0 };
            let eff_dock_w = widgets::nav_dock_width_padded(ui, &tabs_compact, use_pad);
            if eff_dock_w <= total_w {
                ui.vertical_centered(|ui| {
                    widgets::nav_dock_with_pad(
                        ui,
                        &self.theme,
                        &tabs_compact,
                        &mut self.active_tab,
                        use_pad,
                    );
                });
            } else {
                egui::ScrollArea::horizontal()
                    .id_salt("top_nav_scroll")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        widgets::nav_dock_with_pad(
                            ui,
                            &self.theme,
                            &tabs_compact,
                            &mut self.active_tab,
                            use_pad,
                        );
                    });
            }
        }
    }

    fn draw_footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        widgets::card_frame(&self.theme).show(ui, |ui| {
            // Drawer renders ABOVE the pinned status bar so logs open UPWARDS
            if self.logs_open {
                let drawer_max_h = (ctx.screen_rect().height() * 0.24).clamp(72.0, 180.0);
                widgets::recessed_frame(&self.theme).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let eta_txt = if !self.progress_text.is_empty() {
                            format!("{} · {} lines", self.progress_text, self.logs.len())
                        } else {
                            format!("{} log lines", self.logs.len())
                        };
                        ui.label(
                            RichText::new(eta_txt)
                                .monospace()
                                .size(11.0)
                                .color(self.theme.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::small_button(ui, &self.theme, "Export Logs (.txt)", true)
                                .clicked()
                            {
                                self.export_logs_to_file();
                            }
                            if widgets::small_button(ui, &self.theme, "Clear", !self.logs.is_empty())
                                .clicked()
                            {
                                self.logs.clear();
                            }
                        });
                    });
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("footer_log_scroll")
                        .max_height(drawer_max_h)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for line in &self.logs {
                                ui.label(
                                    RichText::new(line)
                                        .monospace()
                                        .size(11.0)
                                        .color(self.theme.text_secondary),
                                );
                            }
                        });
                });
                ui.add_space(8.0);
            }

            let total_w = ui.available_width();
            let status_kind = self.status_kind();
            let show_gpu_badge = total_w >= 680.0;
            let show_inline_progress = !self.progress_text.is_empty() && total_w >= 760.0;

            let logs_label = if self.logs.is_empty() {
                "Logs".to_string()
            } else {
                format!("Logs ({})", self.logs.len())
            };
            let logs_w = ui
                .painter()
                .layout_no_wrap(logs_label, semibold_font(11.8), self.theme.text_primary)
                .size()
                .x
                + 36.0;
            let gpu_label = if !self.generator_available {
                "GPU missing".to_string()
            } else if let Some(be) = self.active_backend.as_deref() {
                be.to_string()
            } else {
                "GPU ready".to_string()
            };
            let gpu_w = if show_gpu_badge {
                ui.painter()
                    .layout_no_wrap(
                        gpu_label.clone(),
                        egui::FontId::proportional(11.0),
                        self.theme.text_primary,
                    )
                    .size()
                    .x
                    + 22.0
            } else {
                0.0
            };
            let progress_txt_w = if show_inline_progress {
                ui.painter()
                    .layout_no_wrap(
                        self.progress_text.clone(),
                        egui::FontId::monospace(11.0),
                        self.theme.text_secondary,
                    )
                    .size()
                    .x
                    + 12.0
            } else {
                0.0
            };

            let right_w = logs_w + 8.0 + 36.0 + gpu_w + progress_txt_w;
            let max_status_w = ((total_w - right_w - 110.0).max(56.0)).min(260.0);
            let measured_status_w = ui
                .painter()
                .layout_no_wrap(
                    self.status_text.clone(),
                    semibold_font(12.2),
                    self.theme.text_primary,
                )
                .size()
                .x;
            let status_label_w = measured_status_w.clamp(48.0, max_status_w);
            let left_w = 16.0 + 8.0 + status_label_w + 10.0;
            let bar_w = (total_w - left_w - right_w - 20.0).max(56.0);

            ui.horizontal(|ui| {
                widgets::status_dot(ui, &self.theme, status_kind);
                ui.allocate_ui_with_layout(
                    egui::vec2(status_label_w, 20.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let resp = ui.add(
                            egui::Label::new(
                                RichText::new(&self.status_text)
                                    .font(semibold_font(12.2))
                                    .color(self.theme.text_primary),
                            )
                            .truncate(),
                        );
                        if measured_status_w > status_label_w {
                            resp.on_hover_text(&self.status_text);
                        }
                    },
                );
                ui.add_space(4.0);
                widgets::progress_bar(ui, &self.theme, self.progress_pct, bar_w, 8.0);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::logs_chevron_button(
                        ui,
                        &self.theme,
                        self.logs_open,
                        self.logs.len(),
                    )
                    .clicked()
                    {
                        self.logs_open = !self.logs_open;
                    }
                    if widgets::oled_moon_button(ui, &self.theme, self.oled_mode).clicked() {
                        self.oled_mode = !self.oled_mode;
                        self.theme = if self.oled_mode {
                            Theme::oled_black()
                        } else {
                            Theme::smoked_charcoal()
                        };
                        self.theme.apply_to_ctx(ctx);
                        let theme_name = if self.oled_mode { "oled" } else { "glass" };
                        self.call("set_ui_theme", json!([theme_name]));
                    }
                    if show_gpu_badge {
                        let can_switch = self.generator_available
                            && !self.generation_running
                            && self.cuda_available;
                        let pill_color = if !self.generator_available {
                            self.theme.coral
                        } else if gpu_label.starts_with("CUDA") {
                            self.theme.accent
                        } else {
                            self.theme.text_muted
                        };
                        let resp = ui.add(
                            egui::Button::new(
                                RichText::new(&gpu_label)
                                    .size(10.8)
                                    .color(pill_color),
                            )
                            .fill(egui::Color32::from_rgba_unmultiplied(
                                pill_color.r(),
                                pill_color.g(),
                                pill_color.b(),
                                28,
                            ))
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                egui::Color32::from_rgba_unmultiplied(
                                    pill_color.r(),
                                    pill_color.g(),
                                    pill_color.b(),
                                    90,
                                ),
                            ))
                            .corner_radius(egui::CornerRadius::same(10)),
                        );
                        let resp = if can_switch {
                            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Click to switch between CUDA and OpenCL")
                        } else if !self.generator_available {
                            resp.on_hover_text("Engine executable not found")
                        } else if self.generation_running {
                            resp.on_hover_text("Cannot switch GPU backend while running")
                        } else {
                            resp.on_hover_text("CUDA not available on this system (OpenCL only)")
                        };
                        if can_switch && resp.clicked() {
                            let currently_cuda = self.backend_pref == "cuda"
                                || self.active_backend.as_deref() == Some("CUDA GPU");
                            let next = if currently_cuda { "opencl" } else { "cuda" };
                            self.backend_pref = next.to_string();
                            self.active_backend = Some(if next == "cuda" {
                                "CUDA GPU".to_string()
                            } else {
                                "OpenCL GPU".to_string()
                            });
                            self.call("set_generator_backend", json!([next]));
                        }
                    }
                    if show_inline_progress {
                        ui.label(
                            RichText::new(&self.progress_text)
                                .monospace()
                                .size(11.0)
                                .color(self.theme.text_secondary),
                        );
                    }
                });
            });
        });
    }
}

impl eframe::App for DecalLabApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let frame_start = self.bench_target.map(|_| std::time::Instant::now());
        self.drain_backend(ctx);
        self.drain_decoded_images(ctx);
        self.handle_dropped_files(ctx);

        let shell_frame = Frame::new()
            .fill(self.theme.bg_base)
            .inner_margin(Margin::symmetric(SHELL_PAD_X, SHELL_PAD_Y));

        egui::TopBottomPanel::top("top_bar")
            .frame(shell_frame)
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.draw_top_bar(ui);
            });

        egui::TopBottomPanel::bottom("footer_dock")
            .frame(shell_frame)
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.draw_footer(ui, ctx);
            });

        let center_frame = Frame::new()
            .fill(self.theme.bg_base)
            .inner_margin(Margin {
                left: SHELL_PAD_X,
                right: SHELL_PAD_X,
                top: 2,
                bottom: 2,
            });

        let selected_pid = self
            .processes
            .get(self.selected_process_idx)
            .cloned()
            .unwrap_or_default();
        let has_proc = !self.processes.is_empty();

        egui::CentralPanel::default()
            .frame(center_frame)
            .show(ctx, |ui| match self.active_tab {
                ActiveTab::Generate => {
                    let mut actions = Vec::new();
                    generate::draw(
                        ui,
                        &self.theme,
                        &mut self.gen_state,
                        self.generation_running,
                        self.generation_paused,
                        true,
                        &mut actions,
                    );
                    for act in actions {
                        match act {
                            GenerateAction::Call { method, args } => self.call(method, args),
                            GenerateAction::SelectImage(p) => self.select_image(p, ctx),
                            GenerateAction::AddLocalImages(paths) => {
                                self.call("add_image_paths", json!([paths]));
                            }
                            GenerateAction::OpenCropImage(p) => {
                                if let Some((tex, orig)) = image_util::load_texture_from_path(ctx, "crop_tex", Path::new(&p), 1200) {
                                    self.crop_modal.open_for_image(p, tex, orig);
                                }
                            }
                            GenerateAction::OpenCropJson(p) => {
                                self.open_crop_json(p);
                            }
                            GenerateAction::OpenSubjectModal(p) => {
                                let img_tex = image_util::load_texture_from_path(ctx, "subj_src_tex", Path::new(&p), 1024).map(|(t, _)| t);
                                self.subject_modal.open_for_image(p.clone(), img_tex);
                                self.call("detect_subject_mask", json!([p, false]));
                                self.call("edgesam_prepare", json!([p]));
                            }
                            GenerateAction::OpenInGamePreview(p) => {
                                self.call("get_ingame_preview_data", json!(["image", p]));
                            }
                            GenerateAction::OpenSavePresetModal => {
                                self.save_preset_modal.open = true;
                            }
                        }
                    }
                }
                ActiveTab::Import => {
                    if let Some(sel) = self.import_state.selected_json.clone() {
                        if self.import_state.preview_texture.is_none()
                            && self.import_state.preview_requested_for.as_deref()
                                != Some(sel.as_str())
                        {
                            self.request_json_preview(ImageSlot::ImportPreview, &sel, 1280);
                        }
                    }
                    let mut actions = Vec::new();
                    import::draw(
                        ui,
                        &self.theme,
                        &mut self.import_state,
                        &selected_pid,
                        has_proc,
                        self.is_admin,
                        &mut actions,
                    );
                    for act in actions {
                        match act {
                            ImportAction::Call { method, args } => self.call(method, args),
                            ImportAction::SelectJson(p) => {
                                self.import_state.selected_json = Some(p.clone());
                                self.import_state.preview_texture = None;
                                self.import_state.preview_vinyl = None;
                                self.import_state.preview_label = Path::new(&p)
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                self.request_json_preview(ImageSlot::ImportPreview, &p, 1280);
                            }
                            ImportAction::OpenInGamePreview(p) => {
                                self.igp_modal.linked_source_path = None;
                                self.igp_modal.linked_json_path = Some(p.clone());
                                self.call("get_ingame_preview_data", json!(["json", p]));
                            }
                            ImportAction::OpenCropJson(p) => {
                                self.open_crop_json(p);
                            }
                        }
                    }
                }
                ActiveTab::Region => {
                    let mut actions = Vec::new();
                    region::draw(
                        ui,
                        &self.theme,
                        &mut self.region_state,
                        &self.gen_state.settings,
                        &mut actions,
                    );
                    for act in actions {
                        let RegionAction::Call { method, args } = act;
                        self.call(method, args);
                    }
                }
                ActiveTab::Draw => {
                    let mut actions = Vec::new();
                    draw::draw(ui, &self.theme, &mut self.draw_state, ctx, &mut actions);
                    for act in actions {
                        match act {
                            DrawAction::Call { method, args } => self.call(method, args),
                            DrawAction::Log(msg) => self.push_log(msg),
                        }
                    }
                }
                ActiveTab::Text => {
                    theme::install_cjk_fonts_once(ctx);
                    let mut actions = Vec::new();
                    text::draw(ui, &self.theme, &mut self.text_state, &mut actions);
                    for act in actions {
                        match act {
                            TextAction::Call { method, args } => self.call(method, args),
                            TextAction::SendToImport(p) => {
                                self.call("add_json_paths", json!([[p.clone()]]));
                                self.select_import_json(p);
                                self.active_tab = ActiveTab::Import;
                            }
                        }
                    }
                }
                ActiveTab::Export => {
                    let mut actions = Vec::new();
                    export::draw(
                        ui,
                        &self.theme,
                        &mut self.export_state,
                        &selected_pid,
                        has_proc,
                        &mut actions,
                    );
                    for act in actions {
                        match act {
                            ExportAction::Call { method, args } => self.call(method, args),
                            ExportAction::AddToImport(p) => {
                                self.call("add_json_paths", json!([[p.clone()]]));
                                self.select_import_json(p);
                                self.active_tab = ActiveTab::Import;
                            }
                            ExportAction::OpenInGamePreview(p) => {
                                self.igp_modal.linked_source_path = None;
                                self.igp_modal.linked_json_path = Some(p.clone());
                                self.call("get_ingame_preview_data", json!(["json", p]));
                            }
                        }
                    }
                }
                ActiveTab::Tutorial => {
                    let url = self.release_url.clone();
                    let mut calls = Vec::new();
                    tutorial::draw(ui, &self.theme, &url, &mut |m, a| {
                        calls.push((m.to_string(), a));
                    });
                    for (m, a) in calls {
                        self.call(&m, a);
                    }
                }
            });

        // Modals
        if let SavePresetResult::Save(name) =
            save_preset::draw(ctx, &self.theme, &mut self.save_preset_modal)
        {
            let prof_label = self
                .gen_state
                .settings
                .get(self.gen_state.selected_profile_idx)
                .map(|p| p.label.clone())
                .unwrap_or_default();
            let vals = self.gen_state.custom_values_json();
            self.call("save_custom_preset", json!([name, prof_label, vals]));
        }

        match update::draw(ctx, &self.theme, &mut self.update_modal) {
            UpdateAction::None => {}
            UpdateAction::Recheck => self.call("check_updates", json!([true])),
            UpdateAction::Install => self.call("install_update", json!([])),
            UpdateAction::OpenRelease(url) => self.call("open_url", json!([url])),
        }

        match crop::draw(ctx, &self.theme, &mut self.crop_modal) {
            CropAction::None => {}
            CropAction::ApplyImage {
                path,
                x,
                y,
                w,
                h,
                replace,
            } => self.call("crop_image", json!([path, x, y, w, h, replace])),
            CropAction::ApplyJson {
                path,
                x,
                y,
                w,
                h,
                mode,
            } => self.call("crop_json", json!([path, x, y, w, h, mode, true])),
            CropAction::OpenInImport {
                path,
                recommended_template,
            } => {
                self.active_tab = ActiveTab::Import;
                self.import_state.selected_json = Some(path.clone());
                self.import_state.preview_texture = None;
                self.import_state.preview_vinyl = None;
                self.import_state.preview_label = Path::new(&path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                if self.import_state.layer_count.trim().is_empty() {
                    if let Some(t) = recommended_template {
                        self.import_state.layer_count = t.to_string();
                    }
                }
                self.request_json_preview(ImageSlot::ImportPreview, &path, 1280);
            }
        }

        match subject::draw(ctx, &self.theme, &mut self.subject_modal) {
            SubjectAction::None => {}
            SubjectAction::Redetect(p) => {
                self.subject_modal.set_loading(true);
                self.call("detect_subject_mask", json!([p, true]));
            }
            SubjectAction::Reset(p) => {
                self.subject_modal.set_loading(true);
                self.call("reset_subject_mask", json!([p]));
            }
            SubjectAction::SamPredict {
                path,
                points,
                mask_w,
                mask_h,
            } => {
                let pts_json: Vec<Value> = points
                    .into_iter()
                    .map(|p| json!({ "x": p.x, "y": p.y, "label": p.label }))
                    .collect();
                self.call("edgesam_predict", json!([path, pts_json, mask_w, mask_h]));
            }
            SubjectAction::Save {
                path,
                mask_data_url,
                feather_px,
            } => {
                self.call(
                    "save_subject_mask_edits",
                    json!([path, mask_data_url, feather_px]),
                );
            }
        }

        match ingame_preview::draw(ctx, &self.theme, &mut self.igp_modal) {
            IgpAction::None => {}
            IgpAction::CropJson(p) => {
                self.open_crop_json(p);
            }
            IgpAction::CropImage(p) => {
                if let Some((tex, orig)) =
                    image_util::load_texture_from_path(ctx, "crop_tex", Path::new(&p), 1200)
                {
                    self.crop_modal.open_for_image(p, tex, orig);
                }
            }
            IgpAction::OpenFile { kind, path } => {
                self.igp_modal.linked_source_path = None;
                self.igp_modal.linked_json_path = None;
                self.call("get_ingame_preview_data", json!([kind, path]));
            }
            IgpAction::SwitchSource { kind, path } => {
                self.call("get_ingame_preview_data", json!([kind, path]));
            }
        }

        if let (Some(t0), Some(target)) = (frame_start, self.bench_target) {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            self.bench_samples_ms.push(ms);
            if self.bench_samples_ms.len() >= target {
                let mut sorted = self.bench_samples_ms.clone();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let avg = sorted.iter().sum::<f64>() / sorted.len().max(1) as f64;
                let p95 = sorted[((sorted.len() * 95) / 100).min(sorted.len() - 1)];
                let max = sorted.last().copied().unwrap_or(0.0);
                println!("BENCH_FRAMES={} avg_ms={avg:.3} p95_ms={p95:.3} max_ms={max:.3}", sorted.len());
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod responsive_tests {
    use super::*;

    fn raw_input(w: f32, h: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            ..Default::default()
        }
    }

    #[test]
    fn all_tabs_fit_without_horizontal_overflow_across_window_sizes() {
        let sizes = [
            (720.0_f32, 480.0_f32),
            (800.0, 520.0),
            (900.0, 600.0),
            (1020.0, 620.0),
            (1320.0, 800.0),
            (1920.0, 1080.0),
        ];
        let theme = Theme::oled_black();

        for &(w, h) in &sizes {
            let ctx = egui::Context::default();
            crate::theme::install_system_fonts(&ctx);
            theme.apply_to_ctx(&ctx);
            let mut gen_state = GenerateState::default();
            let mut imp_state = ImportState::default();
            let mut reg_state = RegionState::default();
            let mut draw_state = DrawState::default();
            let mut text_state = TextState::default();
            let mut exp_state = ExportState::default();

            let pad_x = SHELL_PAD_X as f32;
            let content_w = w - pad_x * 2.0;

            for tab_idx in 0..6 {
                let mut used_right = 0.0_f32;
                let _ = ctx.run(raw_input(w, h), |ctx| {
                    egui::CentralPanel::default()
                        .frame(
                            Frame::new()
                                .fill(theme.bg_base)
                                .inner_margin(Margin::symmetric(SHELL_PAD_X, 2)),
                        )
                        .show(ctx, |ui| {
                            match tab_idx {
                                0 => {
                                    let mut a = Vec::new();
                                    generate::draw(ui, &theme, &mut gen_state, false, false, true, &mut a);
                                }
                                1 => {
                                    let mut a = Vec::new();
                                    import::draw(ui, &theme, &mut imp_state, "FH6", true, false, &mut a);
                                }
                                2 => {
                                    let mut a = Vec::new();
                                    region::draw(ui, &theme, &mut reg_state, &[], &mut a);
                                }
                                3 => {
                                    let mut a = Vec::new();
                                    draw::draw(ui, &theme, &mut draw_state, ctx, &mut a);
                                }
                                4 => {
                                    let mut a = Vec::new();
                                    text::draw(ui, &theme, &mut text_state, &mut a);
                                }
                                _ => {
                                    let mut a = Vec::new();
                                    export::draw(ui, &theme, &mut exp_state, "FH6", true, &mut a);
                                }
                            }
                            used_right = ui.min_rect().right();
                        });
                });
                assert!(
                    used_right <= w - pad_x + 2.0,
                    "tab {tab_idx} overflowed horizontally at {w}x{h}: used_right={used_right:.1}, limit={:.1} (content_w={content_w:.1})",
                    w - pad_x
                );
            }
        }
    }
}
