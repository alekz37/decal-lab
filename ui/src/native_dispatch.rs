//! 100% native Rust backend dispatcher (zero Python runtime required).

use crate::embedded_assets;
use crate::rpc::BackendMsg;
use decal_lab_core::paths::AppPaths;
use decal_lab_core::runner::RunnerEvent;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

const NATIVE_ID_BASE: u64 = 1;

pub struct NativeDispatcher {
    paths: AppPaths,
    engine_exe: PathBuf,
    u2netp_model: PathBuf,
    edgesam_emb: Arc<Mutex<Option<decal_lab_core::ai_seg::EdgeSamEmbedding>>>,
    tx: Sender<BackendMsg>,
    rx: Receiver<BackendMsg>,
    next_id: u64,
    images: Vec<PathBuf>,
    json_files: Vec<PathBuf>,
    cancel_flag: Arc<AtomicBool>,
    pause_flag: Arc<AtomicBool>,
    generation_running: Arc<AtomicBool>,
    engine_cmd_tx: Arc<Mutex<Option<Sender<decal_lab_core::runner::RunnerCommand>>>>,
    latest_release: Arc<Mutex<Option<decal_lab_core::updater::ReleaseInfo>>>,
}

impl NativeDispatcher {
    pub fn new(paths: AppPaths) -> Self {
        let engine_exe = embedded_assets::ensure_engine_exe(&paths);
        let u2netp_model = embedded_assets::ensure_u2netp_model(&paths);
        let (tx, rx) = mpsc::channel();
        Self {
            paths,
            engine_exe,
            u2netp_model,
            edgesam_emb: Arc::new(Mutex::new(None)),
            tx,
            rx,
            next_id: NATIVE_ID_BASE,
            images: Vec::new(),
            json_files: Vec::new(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            pause_flag: Arc::new(AtomicBool::new(false)),
            generation_running: Arc::new(AtomicBool::new(false)),
            engine_cmd_tx: Arc::new(Mutex::new(None)),
            latest_release: Arc::new(Mutex::new(None)),
        }
    }

    pub fn engine_exe(&self) -> &Path {
        &self.engine_exe
    }

    pub fn try_recv(&self) -> Option<BackendMsg> {
        self.rx.try_recv().ok()
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn respond_ok(&self, id: u64, result: Value, ctx: &egui::Context) {
        let _ = self.tx.send(BackendMsg::Response {
            id,
            ok: true,
            result,
            error: None,
        });
        ctx.request_repaint();
    }

    fn respond_err(&self, id: u64, error: String, ctx: &egui::Context) {
        let _ = self.tx.send(BackendMsg::Response {
            id,
            ok: false,
            result: Value::Null,
            error: Some(error),
        });
        ctx.request_repaint();
    }

    fn emit(&self, event: &str, payload: Value, ctx: &egui::Context) {
        let _ = self.tx.send(BackendMsg::Event {
            event: event.to_string(),
            payload,
        });
        ctx.request_repaint();
    }

    fn serialized_images(&self) -> Value {
        let arr: Vec<Value> = self
            .images
            .iter()
            .map(|p| {
                json!({
                    "path": p.to_string_lossy(),
                    "name": p.file_name().and_then(|s| s.to_str()).unwrap_or("image"),
                })
            })
            .collect();
        json!({ "images": arr })
    }

    fn serialized_json_files(&self) -> Value {
        let arr: Vec<Value> = self
            .json_files
            .iter()
            .map(|p| {
                json!({
                    "path": p.to_string_lossy(),
                    "name": p.file_name().and_then(|s| s.to_str()).unwrap_or("vinyl.json"),
                    "layers": decal_lab_core::geometry::drawable_shape_count(p),
                })
            })
            .collect();
        json!({ "json_files": arr })
    }

    fn serialized_settings(&self) -> Vec<Value> {
        embedded_assets::load_bundled_presets(&self.paths)
            .into_iter()
            .map(|p| p.to_json_value())
            .collect()
    }

    fn build_initial_state(&self) -> Value {
        let prefs = decal_lab_core::prefs::load_ui_preferences(&self.paths.preferences_path());
        let procs: Vec<Value> = decal_lab_core::system::list_game_processes()
            .into_iter()
            .map(|p| json!({ "pid": p.pid, "profile": p.profile, "label": p.label }))
            .collect();
        // Leave GPU list empty on the initial synchronous frame so OpenCL ICD loading never
        // blocks window startup; `start_background_checks` populates it asynchronously.
        let settings = self.serialized_settings();
        json!({
            "version": decal_lab_core::updater::APP_VERSION,
            "lang": if prefs.ui_language.is_empty() { "en" } else { &prefs.ui_language },
            "languages": [{"name": "English", "code": "en"}],
            "is_admin": decal_lab_core::system::is_admin(),
            "release_url": decal_lab_core::updater::RELEASES_URL,
            "generator_available": self.engine_exe.is_file(),
            "generation_running": self.generation_running.load(Ordering::Relaxed),
            "generation_paused": self.pause_flag.load(Ordering::Relaxed),
            "parallel_jobs": prefs.generator_parallel_jobs.max(1),
            "max_parallel_jobs": 4,
            "selected_gpu_key": prefs.generator_gpu_device,
            "subject_focus_enabled": prefs.subject_focus_enabled,
            "subject_detail_mode": prefs.subject_detail_mode,
            "ui_theme": prefs.ui_theme,
            "settings": settings,
            "game_profiles": ["fh6", "fh5"],
            "selected_game": "fh6",
            "gpu_devices": [],
            "processes": procs,
            "images": self.serialized_images()["images"],
            "json_files": self.serialized_json_files()["json_files"],
            "logs": [format!("[native] Ready — standalone Rust runtime (engine: {})", self.engine_exe.display())],
        })
    }

    pub fn handle(&mut self, method: &str, args: &Value, ctx: &egui::Context) -> u64 {
        let id = self.alloc_id();
        match method {
            "get_initial_state" => {
                let state = self.build_initial_state();
                self.respond_ok(id, state, ctx);
            }
            "start_background_checks" => {
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    let devices: Vec<Value> = decal_lab_core::gpu::list_gpu_devices(true)
                        .into_iter()
                        .map(|d| d.to_json_value())
                        .collect();
                    let _ = tx.send(BackendMsg::Event {
                        event: "gpu_devices_updated".to_string(),
                        payload: json!({
                            "gpu_devices": devices,
                            "gpu_scan_done": true,
                        }),
                    });
                    ctx_bg.request_repaint();
                });

                let tx_upd = self.tx.clone();
                let ctx_upd = ctx.clone();
                let rel_cache = Arc::clone(&self.latest_release);
                thread::spawn(move || {
                    if let Ok(info) = decal_lab_core::updater::check_latest_release() {
                        let has_update = decal_lab_core::updater::is_newer_version(
                            decal_lab_core::updater::APP_VERSION,
                            &info.tag_name,
                        );
                        let can_auto = has_update && info.asset_url.is_some();
                        let payload = json!({
                            "status": if has_update { "available" } else { "up_to_date" },
                            "current_version": decal_lab_core::updater::APP_VERSION,
                            "latest_version": info.tag_name,
                            "release_url": info.html_url,
                            "notes": info.body,
                            "can_auto_install": can_auto,
                            "update_available": has_update,
                        });
                        if let Ok(mut guard) = rel_cache.lock() {
                            *guard = Some(info);
                        }
                        let _ = tx_upd.send(BackendMsg::Event {
                            event: "update_status".to_string(),
                            payload,
                        });
                        ctx_upd.request_repaint();
                    }
                });

                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            "open_url" => {
                let url = args.get(0).and_then(Value::as_str).unwrap_or("");
                match decal_lab_core::system::open_url(url) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "open_output_folder" => {
                match decal_lab_core::system::open_folder(&self.paths.output_dir()) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "open_preset_folder" => {
                match decal_lab_core::system::open_folder(&self.paths.user_settings_dir()) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "refresh_processes" => {
                let procs: Vec<Value> = decal_lab_core::system::list_game_processes()
                    .into_iter()
                    .map(|p| json!({ "pid": p.pid, "profile": p.profile, "label": p.label }))
                    .collect();
                let is_admin = decal_lab_core::system::is_admin();
                self.emit("processes_updated", json!({ "processes": procs }), ctx);
                self.respond_ok(id, json!({ "ok": true, "is_admin": is_admin }), ctx);
            }
            "refresh_gpu_devices" => {
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    let devices: Vec<Value> = decal_lab_core::gpu::list_gpu_devices(true)
                        .into_iter()
                        .map(|d| d.to_json_value())
                        .collect();
                    let _ = tx.send(BackendMsg::Event {
                        event: "gpu_devices_updated".to_string(),
                        payload: json!({
                            "gpu_devices": devices,
                            "gpu_scan_done": true,
                        }),
                    });
                    ctx_bg.request_repaint();
                });
                self.respond_ok(id, json!({ "started": true }), ctx);
            }
            "set_ui_theme" => {
                let raw = args.get(0).and_then(Value::as_str).unwrap_or("glass");
                let theme = if raw.trim().eq_ignore_ascii_case("oled") {
                    "oled"
                } else {
                    "glass"
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.ui_theme = theme.to_string();
                match decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true, "ui_theme": theme }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "set_glass_mode" => {
                let raw = args.get(0).and_then(Value::as_str).unwrap_or("full");
                let mode = if raw.trim().eq_ignore_ascii_case("eco") {
                    "eco"
                } else {
                    "full"
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.ui_glass_mode = mode.to_string();
                match decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true, "glass_mode": mode }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "set_language" => {
                let code = args.get(0).and_then(Value::as_str).unwrap_or("en");
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.ui_language = code.to_string();
                let _ = decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs);
                self.respond_ok(id, json!({ "ok": true, "lang": code }), ctx);
            }
            "set_gpu_device" => {
                let key = args.get(0).and_then(Value::as_str).unwrap_or("");
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.generator_gpu_device = key.to_string();
                let _ = decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs);
                self.respond_ok(id, json!({ "ok": true, "selected_gpu_key": key }), ctx);
            }
            "set_parallel_jobs" => {
                let jobs = args.get(0).and_then(Value::as_i64).unwrap_or(1).clamp(1, 4) as i32;
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.generator_parallel_jobs = jobs;
                let _ = decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs);
                self.respond_ok(id, json!({ "ok": true, "parallel_jobs": jobs }), ctx);
            }
            "set_subject_focus_prefs" => {
                let enabled = args.get(0).and_then(Value::as_bool).unwrap_or(false);
                let raw_mode = args.get(1).and_then(Value::as_str).unwrap_or("auto");
                let mode = if raw_mode.trim().eq_ignore_ascii_case("manual") {
                    "manual"
                } else {
                    "auto"
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.subject_focus_enabled = enabled;
                prefs.subject_detail_mode = mode.to_string();
                match decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
                    Ok(()) => self.respond_ok(
                        id,
                        json!({
                            "ok": true,
                            "subject_focus_enabled": enabled,
                            "subject_detail_mode": mode,
                        }),
                        ctx,
                    ),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "compute_auto_subject_detail_api" => {
                let empty = serde_json::Map::new();
                let settings = args.get(0).and_then(Value::as_object).unwrap_or(&empty);
                let cov = args.get(1).and_then(Value::as_f64);
                let (fg, bg, ratio) =
                    decal_lab_core::subject::compute_auto_subject_detail(settings, cov);
                self.respond_ok(
                    id,
                    json!({ "subject_detail": fg, "bg_detail": bg, "ratio": ratio }),
                    ctx,
                );
            }
            "detect_subject_mask" => {
                let path_str = args.get(0).and_then(Value::as_str).unwrap_or("").to_string();
                let force = args.get(1).and_then(Value::as_bool).unwrap_or(false);
                let cache_dir = self.paths.data_root.join("runtime").join("subject_masks");
                let model_path = self.u2netp_model.clone();
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    match decal_lab_core::subject::detect_subject_mask_json(
                        &cache_dir,
                        Path::new(&path_str),
                        Some(&model_path),
                        force,
                    ) {
                        Ok(val) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: true,
                                result: val,
                                error: None,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: false,
                                result: Value::Null,
                                error: Some(e),
                            });
                        }
                    }
                    ctx_bg.request_repaint();
                });
            }
            "reset_subject_mask" => {
                let path_str = args.get(0).and_then(Value::as_str).unwrap_or("").to_string();
                let cache_dir = self.paths.data_root.join("runtime").join("subject_masks");
                let model_path = self.u2netp_model.clone();
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    match decal_lab_core::subject::detect_subject_mask_json(
                        &cache_dir,
                        Path::new(&path_str),
                        Some(&model_path),
                        true,
                    ) {
                        Ok(val) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: true,
                                result: val,
                                error: None,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: false,
                                result: Value::Null,
                                error: Some(e),
                            });
                        }
                    }
                    ctx_bg.request_repaint();
                });
            }
            "save_subject_mask_edits" => {
                let path_str = args.get(0).and_then(Value::as_str).unwrap_or("").to_string();
                let mask_url = args.get(1).and_then(Value::as_str).unwrap_or("").to_string();
                let feather_px = args.get(2).and_then(Value::as_u64).unwrap_or(0) as u32;
                let cache_dir = self.paths.data_root.join("runtime").join("subject_masks");
                match decal_lab_core::subject::save_subject_mask_edits_json(
                    &cache_dir,
                    Path::new(&path_str),
                    &mask_url,
                    feather_px,
                ) {
                    Ok(val) => self.respond_ok(id, val, ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "edgesam_prepare" => {
                let path_str = args.get(0).and_then(Value::as_str).unwrap_or("").to_string();
                let models_dir = self
                    .u2netp_model
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| self.paths.data_root.join("runtime").join("models"));
                let emb_cache = Arc::clone(&self.edgesam_emb);
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    let res = (|| -> Result<Value, String> {
                        let p = Path::new(&path_str);
                        if !p.is_file() {
                            return Err("Image file not found".to_string());
                        }
                        if let Ok(g) = emb_cache.lock() {
                            if let Some(ref e) = *g {
                                if e.image_path == p {
                                    return Ok(json!({ "ok": true, "path": path_str, "ready": true }));
                                }
                            }
                        }
                        let (enc, _dec) = decal_lab_core::ai_seg::ensure_edgesam_models(&models_dir)?;
                        let img = image::open(p).map_err(|e| format!("Failed to open image: {e}"))?;
                        let emb = decal_lab_core::ai_seg::encode_edgesam_image(&img, p, &enc)?;
                        if let Ok(mut g) = emb_cache.lock() {
                            *g = Some(emb);
                        }
                        Ok(json!({ "ok": true, "path": path_str, "ready": true }))
                    })();
                    match res {
                        Ok(val) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: true,
                                result: val,
                                error: None,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: false,
                                result: Value::Null,
                                error: Some(e),
                            });
                        }
                    }
                    ctx_bg.request_repaint();
                });
            }
            "edgesam_predict" => {
                let path_str = args.get(0).and_then(Value::as_str).unwrap_or("").to_string();
                let pts_val = args.get(1).and_then(Value::as_array).cloned().unwrap_or_default();
                let out_w = args.get(2).and_then(Value::as_u64).unwrap_or(512).max(16) as u32;
                let out_h = args.get(3).and_then(Value::as_u64).unwrap_or(512).max(16) as u32;
                let models_dir = self
                    .u2netp_model
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| self.paths.data_root.join("runtime").join("models"));
                let emb_cache = Arc::clone(&self.edgesam_emb);
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    let res = (|| -> Result<Value, String> {
                        let pts: Vec<decal_lab_core::ai_seg::SamPoint> = pts_val
                            .iter()
                            .filter_map(|v| {
                                Some(decal_lab_core::ai_seg::SamPoint {
                                    x: v.get("x")?.as_f64()? as f32,
                                    y: v.get("y")?.as_f64()? as f32,
                                    label: v.get("label")?.as_f64()? as f32,
                                })
                            })
                            .collect();
                        if pts.is_empty() {
                            return Err("No EdgeSAM prompt points".to_string());
                        }
                        let (enc, dec) = decal_lab_core::ai_seg::ensure_edgesam_models(&models_dir)?;
                        let emb = {
                            let existing = emb_cache
                                .lock()
                                .ok()
                                .and_then(|g| g.clone())
                                .filter(|e| e.image_path == Path::new(&path_str));
                            match existing {
                                Some(e) => e,
                                None => {
                                    let img = image::open(&path_str)
                                        .map_err(|e| format!("Failed to open image: {e}"))?;
                                    let e = decal_lab_core::ai_seg::encode_edgesam_image(
                                        &img,
                                        Path::new(&path_str),
                                        &enc,
                                    )?;
                                    if let Ok(mut g) = emb_cache.lock() {
                                        *g = Some(e.clone());
                                    }
                                    e
                                }
                            }
                        };
                        let mask = decal_lab_core::ai_seg::decode_edgesam_prompts(
                            &emb, &pts, out_w, out_h, &dec,
                        )?;
                        let url = decal_lab_core::subject::encode_mask_data_url(&mask)?;
                        Ok(json!({
                            "ok": true,
                            "path": path_str,
                            "mask_data_url": url,
                        }))
                    })();
                    match res {
                        Ok(val) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: true,
                                result: val,
                                error: None,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Response {
                                id,
                                ok: false,
                                result: Value::Null,
                                error: Some(e),
                            });
                        }
                    }
                    ctx_bg.request_repaint();
                });
            }
            "add_image_paths" => {
                if let Some(arr) = args.get(0).and_then(Value::as_array) {
                    for v in arr {
                        if let Some(s) = v.as_str() {
                            let p = PathBuf::from(s);
                            if p.is_file() && !self.images.contains(&p) {
                                self.images.push(p);
                            }
                        }
                    }
                }
                let payload = self.serialized_images();
                self.emit("images_updated", payload.clone(), ctx);
                self.respond_ok(id, payload, ctx);
            }
            "remove_image" => {
                if let Some(target) = args.get(0).and_then(Value::as_str) {
                    let t = Path::new(target);
                    self.images.retain(|p| p != t);
                }
                let payload = self.serialized_images();
                self.emit("images_updated", payload.clone(), ctx);
                self.respond_ok(id, payload, ctx);
            }
            "add_json_paths" => {
                if let Some(arr) = args.get(0).and_then(Value::as_array) {
                    for v in arr {
                        if let Some(s) = v.as_str() {
                            let p = PathBuf::from(s);
                            if p.is_file() && !self.json_files.contains(&p) {
                                self.json_files.push(p);
                            }
                        }
                    }
                }
                let payload = self.serialized_json_files();
                self.emit("json_files_updated", payload.clone(), ctx);
                self.respond_ok(id, payload, ctx);
            }
            "remove_json" => {
                if let Some(target) = args.get(0).and_then(Value::as_str) {
                    let t = Path::new(target);
                    self.json_files.retain(|p| p != t);
                }
                let payload = self.serialized_json_files();
                self.emit("json_files_updated", payload.clone(), ctx);
                self.respond_ok(id, payload, ctx);
            }
            "save_drawing_png" => {
                let data_url = args.get(0).and_then(Value::as_str).unwrap_or("");
                let filename = args.get(1).and_then(Value::as_str);
                let add_to_generate = args.get(2).and_then(Value::as_bool).unwrap_or(false);
                match decal_lab_core::draw::save_drawing_png(
                    &self.paths.drawings_dir(),
                    data_url,
                    filename,
                    None,
                ) {
                    Ok(out_path) => {
                        let name = out_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("drawing.png")
                            .to_string();
                        if add_to_generate && !self.images.contains(&out_path) {
                            self.images.push(out_path.clone());
                            self.emit("images_updated", self.serialized_images(), ctx);
                        }
                        let mut resp = json!({
                            "ok": true,
                            "path": out_path.to_string_lossy(),
                            "name": name,
                        });
                        if add_to_generate {
                            resp["images"] = self.serialized_images()["images"].clone();
                        }
                        self.respond_ok(id, resp, ctx);
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "crop_image" => {
                let path_s = args.get(0).and_then(Value::as_str).unwrap_or("");
                let x = args.get(1).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u32;
                let y = args.get(2).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u32;
                let w = args.get(3).and_then(Value::as_f64).unwrap_or(1.0).max(1.0) as u32;
                let h = args.get(4).and_then(Value::as_f64).unwrap_or(1.0).max(1.0) as u32;
                match decal_lab_core::preprocess::crop_image_file(Path::new(path_s), x, y, w, h) {
                    Ok(out_path) => {
                        if !self.images.contains(&out_path) {
                            self.images.push(out_path.clone());
                        }
                        let imgs = self.serialized_images();
                        self.emit("images_updated", imgs.clone(), ctx);
                        self.respond_ok(
                            id,
                            json!({
                                "ok": true,
                                "output_path": out_path.to_string_lossy(),
                                "images": imgs["images"],
                            }),
                            ctx,
                        );
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "crop_json" => {
                let path_s = args.get(0).and_then(Value::as_str).unwrap_or("");
                let x = args.get(1).and_then(Value::as_f64).unwrap_or(0.0);
                let y = args.get(2).and_then(Value::as_f64).unwrap_or(0.0);
                let w = args.get(3).and_then(Value::as_f64).unwrap_or(1.0);
                let h = args.get(4).and_then(Value::as_f64).unwrap_or(1.0);
                let mode = args.get(5).and_then(Value::as_str).unwrap_or("mask_edge");
                match decal_lab_core::geometry::crop_geometry_json_file(
                    Path::new(path_s),
                    x,
                    y,
                    w,
                    h,
                    mode,
                    None,
                ) {
                    Ok(res) => {
                        if !self.json_files.contains(&res.output_path) {
                            self.json_files.push(res.output_path.clone());
                        }
                        let jf = self.serialized_json_files();
                        self.emit("json_files_updated", jf.clone(), ctx);
                        let mut val = serde_json::to_value(&res).unwrap_or_else(|_| json!({}));
                        val["ok"] = json!(true);
                        val["json_files"] = jf["json_files"].clone();
                        self.respond_ok(id, val, ctx);
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "save_custom_preset" => {
                let name_raw = args.get(0).and_then(Value::as_str).unwrap_or("user-preset");
                let clean = decal_lab_core::workspace::safe_stem(name_raw, 48);
                let out_path = self.paths.user_settings_dir().join(format!("{clean}.ini"));
                let mut map: HashMap<String, String> = HashMap::new();
                if let Some(obj) = args.get(2).and_then(Value::as_object) {
                    for (k, v) in obj {
                        let s = match v {
                            Value::String(s) => s.clone(),
                            _ => v.to_string(),
                        };
                        map.insert(k.clone(), s);
                    }
                }
                match decal_lab_core::presets::write_ini_atomic(&out_path, &map) {
                    Ok(()) => {
                        let settings = self.serialized_settings();
                        self.respond_ok(
                            id,
                            json!({ "ok": true, "settings": settings }),
                            ctx,
                        );
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "text_estimate_layers" => {
                let txt = args
                    .get(0)
                    .and_then(|v| v.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let est = decal_lab_core::text::estimate_text_layers(txt, 14);
                self.respond_ok(
                    id,
                    json!({
                        "ok": !est.over_fh6_limit,
                        "total": est.estimated_layers,
                        "drawable": est.estimated_layers,
                    }),
                    ctx,
                );
            }
            "start_generate" => {
                let Some(first_img) = self.images.first().cloned() else {
                    self.respond_err(id, "Add an image before generating.".to_string(), ctx);
                    return id;
                };
                if self.generation_running.swap(true, Ordering::SeqCst) {
                    self.respond_err(id, "Generation is already running.".to_string(), ctx);
                    return id;
                }
                self.cancel_flag.store(false, Ordering::SeqCst);
                self.pause_flag.store(false, Ordering::SeqCst);

                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let tmp_ini = self.paths.data_root.join("runtime").join("settings").join("_active_run.ini");
                let mut ini_map = HashMap::new();
                if let Some(obj) = payload.get("custom_values").and_then(Value::as_object) {
                    for (k, v) in obj {
                        let s = match v {
                            Value::String(s) => s.clone(),
                            _ => v.to_string(),
                        };
                        if !s.trim().is_empty() {
                            ini_map.insert(k.clone(), s);
                        }
                    }
                }
                if ini_map.is_empty() {
                    if let Some(p) = embedded_assets::load_bundled_presets(&self.paths)
                        .into_iter()
                        .find(|p| p.label.to_ascii_lowercase().contains("balanced"))
                    {
                        ini_map = p.values;
                    }
                }

                // Resolve Subject Focus mask & detail balance weights and forward to the engine.
                let sf_obj = payload.get("subject_focus").and_then(Value::as_object);
                let sf_enabled = sf_obj
                    .and_then(|m| m.get("enabled"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let subject_focus_args = if sf_enabled {
                    let cache_dir = self.paths.data_root.join("runtime").join("subject_masks");
                    match decal_lab_core::subject::ensure_subject_mask_file(
                        &cache_dir,
                        &first_img,
                        Some(&self.u2netp_model),
                    ) {
                        Ok((mask_path, cov)) => {
                            let settings_map: serde_json::Map<String, Value> = ini_map
                                .iter()
                                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                                .collect();
                            let resolved = decal_lab_core::subject::resolve_subject_detail_values(
                                sf_obj,
                                &settings_map,
                                Some(cov),
                            );
                            ini_map.insert("subjectFocusEnabled".to_string(), "true".to_string());
                            ini_map.insert("subjectDetailMode".to_string(), resolved.mode.clone());
                            ini_map.insert(
                                "subjectDetail".to_string(),
                                format!("{:.2}", resolved.subject_detail),
                            );
                            ini_map.insert(
                                "bgDetail".to_string(),
                                format!("{:.2}", resolved.bg_detail),
                            );
                            self.emit(
                                "log",
                                json!({
                                    "line": format!(
                                        "[subject] Active ({}): subject={:.2}x bg={:.2}x (ratio {:.2}x, cov {:.0}%, mask={})",
                                        resolved.mode,
                                        resolved.subject_detail,
                                        resolved.bg_detail,
                                        resolved.ratio,
                                        cov * 100.0,
                                        mask_path.file_name().and_then(|s| s.to_str()).unwrap_or("mask.png")
                                    )
                                }),
                                ctx,
                            );
                            Some(decal_lab_core::runner::SubjectFocusArgs {
                                mask_path,
                                subject_detail: resolved.subject_detail as f32,
                                bg_detail: resolved.bg_detail as f32,
                            })
                        }
                        Err(e) => {
                            ini_map.insert("subjectFocusEnabled".to_string(), "false".to_string());
                            self.emit(
                                "log",
                                json!({
                                    "line": format!("[subject] Warning: mask unavailable ({e}); running without subject focus")
                                }),
                                ctx,
                            );
                            None
                        }
                    }
                } else {
                    ini_map.insert("subjectFocusEnabled".to_string(), "false".to_string());
                    None
                };

                let _ = decal_lab_core::presets::write_ini_atomic(&tmp_ini, &ini_map);

                let out_base = decal_lab_core::workspace::generator_json_output_base(
                    &self.paths.output_dir(),
                    &first_img,
                    ini_map.get("preprocessMode").map(String::as_str),
                );
                let preview_path = decal_lab_core::workspace::generator_live_preview_path(
                    &self.paths.output_dir(),
                    &first_img,
                );
                let (ev_tx, ev_rx) = mpsc::channel();
                let (cmd_tx, cmd_rx) = mpsc::channel();
                if let Ok(mut slot) = self.engine_cmd_tx.lock() {
                    *slot = Some(cmd_tx);
                }
                let cancel = Arc::clone(&self.cancel_flag);
                let pause = Arc::clone(&self.pause_flag);
                let running = Arc::clone(&self.generation_running);
                let cmd_slot = Arc::clone(&self.engine_cmd_tx);
                let engine_exe = self.engine_exe.clone();
                let tx_ui = self.tx.clone();
                let ctx_bg = ctx.clone();

                let spawn_res = decal_lab_core::runner::spawn_engine(
                    engine_exe,
                    first_img,
                    tmp_ini,
                    out_base.clone(),
                    preview_path,
                    subject_focus_args,
                    cancel,
                    pause,
                    cmd_rx,
                    ev_tx,
                );
                if let Err(err) = spawn_res {
                    if let Ok(mut slot) = self.engine_cmd_tx.lock() {
                        *slot = None;
                    }
                    self.generation_running.store(false, Ordering::SeqCst);
                    self.respond_err(id, err, ctx);
                    return id;
                }

                self.emit(
                    "status",
                    json!({
                        "label": "Running",
                        "state": "running",
                        "generation_running": true,
                        "generation_paused": false,
                    }),
                    ctx,
                );
                thread::spawn(move || {
                    for ev in ev_rx {
                        match ev {
                            RunnerEvent::Log(line) => {
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "log".to_string(),
                                    payload: json!({ "line": line }),
                                });
                            }
                            RunnerEvent::Progress { percent, text } => {
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "progress".to_string(),
                                    payload: json!({ "percent": percent, "text": text }),
                                });
                            }
                            RunnerEvent::Preview(path) => {
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "preview_updated".to_string(),
                                    payload: json!({ "path": path.to_string_lossy() }),
                                });
                            }
                            RunnerEvent::PausedJson(path) => {
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "paused_json_updated".to_string(),
                                    payload: json!({ "path": path.to_string_lossy() }),
                                });
                            }
                            RunnerEvent::Paused => {
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "status".to_string(),
                                    payload: json!({
                                        "label": "Paused",
                                        "state": "paused",
                                        "generation_running": true,
                                        "generation_paused": true,
                                    }),
                                });
                            }
                            RunnerEvent::Resumed => {
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "status".to_string(),
                                    payload: json!({
                                        "label": "Running",
                                        "state": "running",
                                        "generation_running": true,
                                        "generation_paused": false,
                                    }),
                                });
                            }
                            RunnerEvent::Finished { ok, message } => {
                                running.store(false, Ordering::SeqCst);
                                if let Ok(mut slot) = cmd_slot.lock() {
                                    *slot = None;
                                }
                                let out_json = out_base.with_extension("json");
                                if ok && out_json.is_file() {
                                    let out_str = out_json.to_string_lossy().to_string();
                                    let _ = tx_ui.send(BackendMsg::Event {
                                        event: "outputs_updated".to_string(),
                                        payload: json!({
                                            "outputs": [{ "path": out_str }],
                                            "show_preview": true,
                                        }),
                                    });
                                    let _ = tx_ui.send(BackendMsg::Event {
                                        event: "log".to_string(),
                                        payload: json!({ "line": format!("[output] {}", out_json.display()) }),
                                    });
                                }
                                let _ = tx_ui.send(BackendMsg::Event {
                                    event: "status".to_string(),
                                    payload: json!({
                                        "label": message,
                                        "state": if ok { "done" } else { "failed" },
                                        "generation_running": false,
                                        "generation_paused": false,
                                    }),
                                });
                            }
                        }
                        ctx_bg.request_repaint();
                    }
                    running.store(false, Ordering::SeqCst);
                    if let Ok(mut slot) = cmd_slot.lock() {
                        *slot = None;
                    }
                });
                self.respond_ok(id, json!({ "ok": true, "started": true }), ctx);
            }
            "pause_generate" => {
                if self.generation_running.load(Ordering::SeqCst) {
                    let sent = self
                        .engine_cmd_tx
                        .lock()
                        .ok()
                        .and_then(|slot| {
                            slot.as_ref()
                                .map(|tx| tx.send(decal_lab_core::runner::RunnerCommand::Pause).is_ok())
                        })
                        .unwrap_or(false);
                    if sent && self.generation_running.load(Ordering::SeqCst) {
                        self.pause_flag.store(true, Ordering::SeqCst);
                        self.emit(
                            "status",
                            json!({
                                "label": "Paused",
                                "state": "paused",
                                "generation_running": true,
                                "generation_paused": true,
                            }),
                            ctx,
                        );
                    }
                }
                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            "resume_generate" => {
                if self.generation_running.load(Ordering::SeqCst) {
                    let sent = self
                        .engine_cmd_tx
                        .lock()
                        .ok()
                        .and_then(|slot| {
                            slot.as_ref()
                                .map(|tx| tx.send(decal_lab_core::runner::RunnerCommand::Resume).is_ok())
                        })
                        .unwrap_or(false);
                    if sent && self.generation_running.load(Ordering::SeqCst) {
                        self.pause_flag.store(false, Ordering::SeqCst);
                        self.emit(
                            "status",
                            json!({
                                "label": "Running",
                                "state": "running",
                                "generation_running": true,
                                "generation_paused": false,
                            }),
                            ctx,
                        );
                    }
                }
                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            "stop_generate" => {
                self.cancel_flag.store(true, Ordering::SeqCst);
                self.pause_flag.store(false, Ordering::SeqCst);
                if let Ok(slot) = self.engine_cmd_tx.lock() {
                    if let Some(ref tx) = *slot {
                        let _ = tx.send(decal_lab_core::runner::RunnerCommand::Stop);
                    }
                }
                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            "get_ingame_preview_data" => {
                let kind = args.get(0).and_then(Value::as_str).unwrap_or("");
                let raw_path = args.get(1).and_then(Value::as_str).unwrap_or("");
                let path = PathBuf::from(raw_path);
                if raw_path.is_empty() || !path.is_file() {
                    self.respond_ok(
                        id,
                        json!({
                            "ok": false,
                            "error": format!("Preview file not found: {raw_path}"),
                        }),
                        ctx,
                    );
                } else {
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(raw_path)
                        .to_string();
                    if kind == "json"
                        || (kind.is_empty()
                            && raw_path.to_ascii_lowercase().ends_with(".json"))
                    {
                        match crate::json_renderer::parse_vinyl_json_file(&path) {
                            Some(vinyl) => {
                                let shapes: Vec<Value> = vinyl
                                    .shapes
                                    .iter()
                                    .map(|s| {
                                        json!([
                                            s.shape_type,
                                            s.r,
                                            s.g,
                                            s.b,
                                            s.a,
                                            s.x,
                                            s.y,
                                            s.w,
                                            s.h,
                                            s.rot_deg,
                                            s.skew,
                                        ])
                                    })
                                    .collect();
                                self.respond_ok(
                                    id,
                                    json!({
                                        "ok": true,
                                        "kind": "json",
                                        "mode": "vector",
                                        "path": raw_path,
                                        "name": name,
                                        "width": vinyl.width,
                                        "height": vinyl.height,
                                        "background": [vinyl.bg[0], vinyl.bg[1], vinyl.bg[2], vinyl.bg[3]],
                                        "shapes": shapes,
                                    }),
                                    ctx,
                                );
                            }
                            None => {
                                self.respond_ok(
                                    id,
                                    json!({
                                        "ok": false,
                                        "error": format!("Could not parse vinyl JSON: {name}"),
                                    }),
                                    ctx,
                                );
                            }
                        }
                    } else {
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                use base64::Engine as _;
                                let ext = path
                                    .extension()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_ascii_lowercase();
                                let mime = match ext.as_str() {
                                    "png" => "image/png",
                                    "jpg" | "jpeg" => "image/jpeg",
                                    "bmp" => "image/bmp",
                                    "webp" => "image/webp",
                                    _ => "application/octet-stream",
                                };
                                let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                                let (w, h) = image::image_dimensions(&path).unwrap_or((0, 0));
                                let linked_json = {
                                    let candidate =
                                        decal_lab_core::workspace::generator_json_output_base(
                                            &self.paths.output_dir(),
                                            &path,
                                            None,
                                        )
                                        .with_extension("json");
                                    if candidate.is_file() {
                                        Some(candidate.to_string_lossy().to_string())
                                    } else {
                                        let stem = path
                                            .file_stem()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("")
                                            .to_ascii_lowercase();
                                        self.json_files
                                            .iter()
                                            .find(|jp| {
                                                jp.file_stem()
                                                    .and_then(|s| s.to_str())
                                                    .map(|s| s.to_ascii_lowercase() == stem)
                                                    .unwrap_or(false)
                                            })
                                            .map(|jp| jp.to_string_lossy().to_string())
                                    }
                                };
                                self.respond_ok(
                                    id,
                                    json!({
                                        "ok": true,
                                        "kind": "image",
                                        "mode": "raster",
                                        "path": raw_path,
                                        "name": name,
                                        "linked_json": linked_json,
                                        "width": w,
                                        "height": h,
                                        "data_url": format!("data:{mime};base64,{b64}"),
                                    }),
                                    ctx,
                                );
                            }
                            Err(e) => {
                                self.respond_ok(
                                    id,
                                    json!({
                                        "ok": false,
                                        "error": format!("Failed to read image '{name}': {e}"),
                                    }),
                                    ctx,
                                );
                            }
                        }
                    }
                }
            }
            "check_updates" => {
                self.emit(
                    "update_status",
                    json!({
                        "status": "checking",
                        "current_version": decal_lab_core::updater::APP_VERSION,
                        "release_url": decal_lab_core::updater::RELEASES_URL,
                        "can_auto_install": false,
                    }),
                    ctx,
                );
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                let rel_cache = Arc::clone(&self.latest_release);
                thread::spawn(move || {
                    let payload = match decal_lab_core::updater::check_latest_release() {
                        Ok(info) => {
                            let has_update = decal_lab_core::updater::is_newer_version(
                                decal_lab_core::updater::APP_VERSION,
                                &info.tag_name,
                            );
                            let can_auto = has_update && info.asset_url.is_some();
                            let p = json!({
                                "status": if has_update { "available" } else { "up_to_date" },
                                "current_version": decal_lab_core::updater::APP_VERSION,
                                "latest_version": info.tag_name,
                                "release_url": info.html_url,
                                "notes": info.body,
                                "can_auto_install": can_auto,
                                "update_available": has_update,
                            });
                            if let Ok(mut guard) = rel_cache.lock() {
                                *guard = Some(info);
                            }
                            p
                        }
                        Err(err) => json!({
                            "status": "error",
                            "current_version": decal_lab_core::updater::APP_VERSION,
                            "release_url": decal_lab_core::updater::RELEASES_URL,
                            "can_auto_install": false,
                            "error": err,
                        }),
                    };
                    let _ = tx.send(BackendMsg::Event {
                        event: "update_status".to_string(),
                        payload,
                    });
                    ctx_bg.request_repaint();
                });
                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            "install_update" => {
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                let rel_cache = Arc::clone(&self.latest_release);
                self.emit(
                    "update_status",
                    json!({
                        "status": "downloading",
                        "current_version": decal_lab_core::updater::APP_VERSION,
                        "progress": 0.0,
                    }),
                    ctx,
                );
                thread::spawn(move || {
                    let info = {
                        let cached = rel_cache.lock().ok().and_then(|g| g.clone());
                        match cached {
                            Some(i) => Ok(i),
                            None => decal_lab_core::updater::check_latest_release(),
                        }
                    };
                    let info = match info {
                        Ok(i) => i,
                        Err(err) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "update_status".to_string(),
                                payload: json!({
                                    "status": "error",
                                    "current_version": decal_lab_core::updater::APP_VERSION,
                                    "error": err,
                                }),
                            });
                            ctx_bg.request_repaint();
                            return;
                        }
                    };
                    let Some(url) = info.asset_url.clone() else {
                        let _ = tx.send(BackendMsg::Event {
                            event: "update_status".to_string(),
                            payload: json!({
                                "status": "error",
                                "current_version": decal_lab_core::updater::APP_VERSION,
                                "release_url": info.html_url,
                                "error": "No downloadable Windows .exe asset found in the latest release.",
                            }),
                        });
                        ctx_bg.request_repaint();
                        return;
                    };
                    let target_exe = match std::env::current_exe() {
                        Ok(p) => p,
                        Err(err) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "update_status".to_string(),
                                payload: json!({
                                    "status": "error",
                                    "current_version": decal_lab_core::updater::APP_VERSION,
                                    "error": format!("Cannot locate current executable: {err}"),
                                }),
                            });
                            ctx_bg.request_repaint();
                            return;
                        }
                    };
                    let staged = std::env::temp_dir()
                        .join(format!("decal-lab-update-{}.exe", std::process::id()));
                    let tx_prog = tx.clone();
                    let ctx_prog = ctx_bg.clone();
                    let dl = decal_lab_core::updater::download_update_exe(
                        &url,
                        &staged,
                        info.asset_size,
                        move |pct| {
                            let _ = tx_prog.send(BackendMsg::Event {
                                event: "update_status".to_string(),
                                payload: json!({
                                    "status": "downloading",
                                    "current_version": decal_lab_core::updater::APP_VERSION,
                                    "latest_version": info.tag_name,
                                    "progress": pct,
                                }),
                            });
                            ctx_prog.request_repaint();
                        },
                    );
                    if let Err(err) = dl {
                        let _ = tx.send(BackendMsg::Event {
                            event: "update_status".to_string(),
                            payload: json!({
                                "status": "error",
                                "current_version": decal_lab_core::updater::APP_VERSION,
                                "release_url": info.html_url,
                                "error": err,
                            }),
                        });
                        ctx_bg.request_repaint();
                        return;
                    }
                    let _ = tx.send(BackendMsg::Event {
                        event: "update_status".to_string(),
                        payload: json!({
                            "status": "restarting",
                            "current_version": decal_lab_core::updater::APP_VERSION,
                            "progress": 100.0,
                        }),
                    });
                    ctx_bg.request_repaint();
                    if let Err(err) =
                        decal_lab_core::updater::spawn_replace_and_restart(&staged, &target_exe)
                    {
                        let _ = std::fs::remove_file(&staged);
                        let _ = tx.send(BackendMsg::Event {
                            event: "update_status".to_string(),
                            payload: json!({
                                "status": "error",
                                "current_version": decal_lab_core::updater::APP_VERSION,
                                "error": err,
                            }),
                        });
                        ctx_bg.request_repaint();
                        return;
                    }
                    ctx_bg.send_viewport_cmd(egui::ViewportCommand::Close);
                });
                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            _ => {
                self.respond_ok(
                    id,
                    json!({
                        "ok": false,
                        "error": format!("'{method}' is not yet ported in the standalone Rust binary."),
                    }),
                    ctx,
                );
            }
        }
        id
    }
}
