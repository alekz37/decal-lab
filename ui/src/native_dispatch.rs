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
    region_state: Arc<Mutex<decal_lab_core::region::RegionWorkflowState>>,
    last_exported_json: Arc<Mutex<Option<PathBuf>>>,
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
            region_state: Arc::new(Mutex::new(decal_lab_core::region::RegionWorkflowState::default())),
            last_exported_json: Arc::new(Mutex::new(None)),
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
            "generator_backend": prefs.generator_backend,
            "cuda_available": cfg!(windows) && Path::new(r"C:\Windows\System32\nvcuda.dll").is_file(),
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
            "set_generator_backend" => {
                let raw = args.get(0).and_then(Value::as_str).unwrap_or("auto");
                let norm = raw.trim().to_ascii_lowercase();
                let backend = match norm.as_str() {
                    "cuda" => "cuda",
                    "opencl" => "opencl",
                    _ => "auto",
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = decal_lab_core::prefs::load_ui_preferences(&prefs_path);
                prefs.generator_backend = backend.to_string();
                match decal_lab_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
                    Ok(()) => self.respond_ok(
                        id,
                        json!({ "ok": true, "generator_backend": backend }),
                        ctx,
                    ),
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
                let feather_px = args.get(2).and_then(Value::as_u64).unwrap_or(0).min(u32::MAX as u64) as u32;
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
                let base_label = args.get(1).and_then(Value::as_str).unwrap_or("");
                let clean = decal_lab_core::workspace::safe_stem(name_raw, 48);
                let out_path = self.paths.user_settings_dir().join(format!("{clean}.ini"));
                let mut map: HashMap<String, String> = embedded_assets::load_bundled_presets(&self.paths)
                    .into_iter()
                    .find(|p| !base_label.is_empty() && p.label == base_label)
                    .map(|p| p.values)
                    .unwrap_or_default();
                if let Some(obj) = args.get(2).and_then(Value::as_object) {
                    for (k, v) in obj {
                        let s = match v {
                            Value::String(s) => s.clone(),
                            _ => v.to_string(),
                        };
                        if !s.trim().is_empty() {
                            map.insert(k.clone(), s);
                        }
                    }
                }
                match decal_lab_core::presets::write_ini_atomic(&out_path, &map) {
                    Ok(()) => {
                        let profiles = embedded_assets::load_bundled_presets(&self.paths);
                        let selected_label = profiles
                            .iter()
                            .find(|p| p.path == out_path)
                            .map(|p| p.label.clone());
                        let settings: Vec<Value> = profiles
                            .into_iter()
                            .map(|p| p.to_json_value())
                            .collect();
                        let mut resp = json!({ "ok": true, "settings": settings });
                        if let Some(lbl) = selected_label {
                            resp["selected_profile_label"] = json!(lbl);
                        }
                        self.respond_ok(id, resp, ctx);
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
                let queue = self.images.clone();
                if queue.is_empty() {
                    self.respond_err(id, "Add an image before generating.".to_string(), ctx);
                    return id;
                }
                if self.generation_running.swap(true, Ordering::SeqCst) {
                    self.respond_err(id, "Generation is already running.".to_string(), ctx);
                    return id;
                }
                self.cancel_flag.store(false, Ordering::SeqCst);
                self.pause_flag.store(false, Ordering::SeqCst);

                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let profile_label = payload
                    .get("profile_label")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let tmp_ini = self.paths.data_root.join("runtime").join("settings").join("_active_run.ini");
                let presets = embedded_assets::load_bundled_presets(&self.paths);
                let mut base_ini_map = presets
                    .iter()
                    .find(|p| !profile_label.is_empty() && p.label == profile_label)
                    .or_else(|| {
                        presets
                            .iter()
                            .find(|p| p.label.to_ascii_lowercase().starts_with("4.") || p.label.to_ascii_lowercase().contains("high"))
                    })
                    .or_else(|| presets.first())
                    .map(|p| p.values.clone())
                    .unwrap_or_default();
                let use_custom = payload.get("use_custom").and_then(Value::as_bool).unwrap_or(false);
                if use_custom {
                    if let Some(obj) = payload.get("custom_values").and_then(Value::as_object) {
                        for (k, v) in obj {
                            let s = match v {
                                Value::String(s) => s.clone(),
                                _ => v.to_string(),
                            };
                            if !s.trim().is_empty() {
                                base_ini_map.insert(k.clone(), s);
                            }
                        }
                    }
                }

                let sf_obj = payload.get("subject_focus").and_then(Value::as_object).cloned();
                let sf_enabled = sf_obj
                    .as_ref()
                    .and_then(|m| m.get("enabled"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let out_dir = self.paths.output_dir();
                let mask_cache_dir = self.paths.data_root.join("runtime").join("subject_masks");
                let u2netp_model = self.u2netp_model.clone();
                let cancel = Arc::clone(&self.cancel_flag);
                let pause = Arc::clone(&self.pause_flag);
                let running = Arc::clone(&self.generation_running);
                let cmd_slot = Arc::clone(&self.engine_cmd_tx);
                let engine_exe = self.engine_exe.clone();
                let tx_ui = self.tx.clone();
                let ctx_bg = ctx.clone();

                let prefs = decal_lab_core::prefs::load_ui_preferences(&self.paths.preferences_path());
                let gpu_devices = decal_lab_core::gpu::list_gpu_devices(false);
                let selected_gpu = decal_lab_core::gpu::find_device(&prefs.generator_gpu_device, &gpu_devices);
                let mut gpu_env_overrides =
                    decal_lab_core::gpu::device_env_overrides(selected_gpu, &gpu_devices);
                let backend_pref: Option<String> = match selected_gpu {
                    Some(dev) => {
                        gpu_env_overrides.insert("DECAL_LAB_GPU_NAME".to_string(), dev.name.clone());
                        gpu_env_overrides.insert("DECAL_LAB_GPU_VENDOR".to_string(), dev.vendor_kind.clone());
                        let chosen_backend = match prefs.generator_backend.as_str() {
                            "opencl" => "opencl",
                            "cuda" if dev.vendor_kind == "nvidia" => "cuda",
                            "cuda" => "opencl",
                            _ if dev.vendor_kind == "nvidia" => "auto",
                            _ => "opencl",
                        };
                        self.emit(
                            "log",
                            json!({
                                "line": format!(
                                    "[gpu] Using selected device: {} (backend={chosen_backend})",
                                    dev.name
                                )
                            }),
                            ctx,
                        );
                        Some(chosen_backend.to_string())
                    }
                    None => Some(prefs.generator_backend.clone()),
                };
                if prefs.generator_parallel_jobs > 1 && queue.len() > 1 {
                    self.emit(
                        "log",
                        json!({
                            "line": format!(
                                "[queue] Native runner processing {} images sequentially (parallel_jobs={} requested).",
                                queue.len(),
                                prefs.generator_parallel_jobs
                            )
                        }),
                        ctx,
                    );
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
                    let total_jobs = queue.len();
                    let mut all_ok = true;
                    let mut last_message = "Ready".to_string();
                    let mut produced_outputs: Vec<Value> = Vec::new();

                    for (idx, img_path) in queue.into_iter().enumerate() {
                        if cancel.load(Ordering::SeqCst) {
                            all_ok = false;
                            last_message = "Stopped".to_string();
                            break;
                        }
                        if total_jobs > 1 {
                            let fname = img_path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("image");
                            let _ = tx_ui.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({
                                    "line": format!("[queue] ({}/{}) Starting {fname}", idx + 1, total_jobs)
                                }),
                            });
                            ctx_bg.request_repaint();
                        }

                        let mut ini_map = base_ini_map.clone();
                        let subject_focus_args = if sf_enabled {
                            match decal_lab_core::subject::ensure_subject_mask_file(
                                &mask_cache_dir,
                                &img_path,
                                Some(&u2netp_model),
                            ) {
                                Ok((mask_path, cov)) => {
                                    let settings_map: serde_json::Map<String, Value> = ini_map
                                        .iter()
                                        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                                        .collect();
                                    let resolved = decal_lab_core::subject::resolve_subject_detail_values(
                                        sf_obj.as_ref(),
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
                                    let _ = tx_ui.send(BackendMsg::Event {
                                        event: "log".to_string(),
                                        payload: json!({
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
                                    });
                                    Some(decal_lab_core::runner::SubjectFocusArgs {
                                        mask_path,
                                        subject_detail: resolved.subject_detail as f32,
                                        bg_detail: resolved.bg_detail as f32,
                                    })
                                }
                                Err(e) => {
                                    ini_map.insert("subjectFocusEnabled".to_string(), "false".to_string());
                                    let _ = tx_ui.send(BackendMsg::Event {
                                        event: "log".to_string(),
                                        payload: json!({
                                            "line": format!("[subject] Warning: mask unavailable ({e}); running without subject focus")
                                        }),
                                    });
                                    None
                                }
                            }
                        } else {
                            ini_map.insert("subjectFocusEnabled".to_string(), "false".to_string());
                            None
                        };

                        let _ = decal_lab_core::presets::write_ini_atomic(&tmp_ini, &ini_map);
                        let out_base = decal_lab_core::workspace::generator_json_output_base(
                            &out_dir,
                            &img_path,
                            ini_map.get("preprocessMode").map(String::as_str),
                        );
                        let preview_path = decal_lab_core::workspace::generator_live_preview_path(
                            &out_dir,
                            &img_path,
                        );
                        let (ev_tx, ev_rx) = mpsc::channel();
                        let (cmd_tx, cmd_rx) = mpsc::channel();
                        if let Ok(mut slot) = cmd_slot.lock() {
                            *slot = Some(cmd_tx);
                        }

                        let spawn_res = decal_lab_core::runner::spawn_engine(
                            engine_exe.clone(),
                            img_path,
                            tmp_ini.clone(),
                            out_base.clone(),
                            preview_path,
                            subject_focus_args,
                            backend_pref.clone(),
                            gpu_env_overrides.clone(),
                            Arc::clone(&cancel),
                            Arc::clone(&pause),
                            cmd_rx,
                            ev_tx,
                        );
                        if let Err(err) = spawn_res {
                            if let Ok(mut slot) = cmd_slot.lock() {
                                *slot = None;
                            }
                            all_ok = false;
                            last_message = err;
                            break;
                        }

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
                                    pause.store(true, Ordering::SeqCst);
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
                                    pause.store(false, Ordering::SeqCst);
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
                                    if let Ok(mut slot) = cmd_slot.lock() {
                                        *slot = None;
                                    }
                                    let out_json = PathBuf::from(format!("{}.json", out_base.display()));
                                    if ok && out_json.is_file() {
                                        let out_str = out_json.to_string_lossy().to_string();
                                        produced_outputs.push(json!({ "path": out_str }));
                                        let _ = tx_ui.send(BackendMsg::Event {
                                            event: "outputs_updated".to_string(),
                                            payload: json!({
                                                "outputs": produced_outputs,
                                                "show_preview": true,
                                            }),
                                        });
                                        let _ = tx_ui.send(BackendMsg::Event {
                                            event: "log".to_string(),
                                            payload: json!({ "line": format!("[output] {}", out_json.display()) }),
                                        });
                                    }
                                    if !ok {
                                        all_ok = false;
                                    }
                                    last_message = message;
                                }
                            }
                            ctx_bg.request_repaint();
                        }
                    }

                    running.store(false, Ordering::SeqCst);
                    pause.store(false, Ordering::SeqCst);
                    if let Ok(mut slot) = cmd_slot.lock() {
                        *slot = None;
                    }
                    let _ = tx_ui.send(BackendMsg::Event {
                        event: "status".to_string(),
                        payload: json!({
                            "label": last_message,
                            "state": if all_ok { "done" } else if cancel.load(Ordering::SeqCst) { "stopped" } else { "failed" },
                            "generation_running": false,
                            "generation_paused": false,
                        }),
                    });
                    ctx_bg.request_repaint();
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
                        self.emit(
                            "status",
                            json!({
                                "label": "Pausing…",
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
            "region_set_image" => {
                let path_str = args.get(0).and_then(Value::as_str).unwrap_or("");
                let p = PathBuf::from(path_str);
                if !p.is_file() {
                    self.respond_err(id, format!("Region image not found: {}", p.display()), ctx);
                } else {
                    let val = {
                        let mut rs = self.region_state.lock().unwrap_or_else(|e| e.into_inner());
                        rs.set_image(p);
                        rs.to_json_value()
                    };
                    self.emit("region_state", val.clone(), ctx);
                    self.respond_ok(id, json!({ "ok": true, "path": path_str, "state": val }), ctx);
                }
            }
            "region_restore_checkpoint" => {
                let idx = args.get(0).and_then(Value::as_u64).unwrap_or(0) as usize;
                let res = {
                    let mut rs = self.region_state.lock().unwrap_or_else(|e| e.into_inner());
                    let restored = rs.restore_checkpoint(idx).map(|_| ());
                    restored.map(|_| rs.to_json_value())
                };
                match res {
                    Ok(val) => {
                        self.emit("region_state", val.clone(), ctx);
                        self.respond_ok(id, json!({ "ok": true, "state": val }), ctx);
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "region_save_result_json" => {
                let dest = args.get(0).and_then(Value::as_str).unwrap_or("").trim();
                let current_json = self.region_state.lock().unwrap_or_else(|e| e.into_inner()).current_json_path.clone();
                match current_json {
                    Some(src) if src.is_file() => {
                        let target = if dest.is_empty() {
                            self.paths.output_dir().join(src.file_name().unwrap_or_default())
                        } else {
                            PathBuf::from(dest)
                        };
                        if let Some(parent) = target.parent() {
                            if let Err(e) = std::fs::create_dir_all(parent) {
                                self.respond_err(id, format!("Failed to create output dir: {e}"), ctx);
                                return id;
                            }
                        }
                        match std::fs::copy(&src, &target) {
                            Ok(_) => self.respond_ok(id, json!({ "ok": true, "path": target.to_string_lossy() }), ctx),
                            Err(e) => self.respond_err(id, format!("Failed to save region JSON: {e}"), ctx),
                        }
                    }
                    _ => self.respond_err(id, "No region result JSON available yet.".to_string(), ctx),
                }
            }
            "region_open_result_folder" | "open_full_shape_folder" | "text_open_output_folder" => {
                let dir = self.paths.output_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = decal_lab_core::system::open_folder(&dir);
                self.respond_ok(id, json!({ "ok": true, "path": dir.to_string_lossy() }), ctx);
            }
            "import_preset_file" => {
                let src_str = args.get(0).and_then(Value::as_str).unwrap_or("").trim();
                let src = PathBuf::from(src_str);
                if !src.is_file() {
                    self.respond_err(id, "Preset INI file not found.".to_string(), ctx);
                } else {
                    let dst_dir = self.paths.user_settings_dir();
                    let _ = std::fs::create_dir_all(&dst_dir);
                    let fname = src.file_name().unwrap_or_default();
                    let dst = dst_dir.join(fname);
                    match std::fs::copy(&src, &dst) {
                        Ok(_) => {
                            let settings = self.serialized_settings();
                            self.respond_ok(id, json!({ "ok": true, "settings": settings }), ctx);
                        }
                        Err(e) => self.respond_err(id, format!("Failed to import preset: {e}"), ctx),
                    }
                }
            }
            "use_generated_outputs" => {
                fn collect_json_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
                    if depth == 0 {
                        return;
                    }
                    if let Ok(entries) = std::fs::read_dir(dir) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            if p.is_dir() {
                                collect_json_files(&p, out, depth - 1);
                            } else if p
                                .extension()
                                .and_then(|s| s.to_str())
                                .map(|s| s.eq_ignore_ascii_case("json"))
                                .unwrap_or(false)
                            {
                                out.push(p);
                            }
                        }
                    }
                }
                let out_dir = self.paths.output_dir();
                let mut found: Vec<PathBuf> = Vec::new();
                collect_json_files(&out_dir, &mut found, 3);
                let mut added = 0usize;
                for p in found {
                    if !self.json_files.contains(&p) {
                        self.json_files.push(p);
                        added += 1;
                    }
                }
                let payload = self.serialized_json_files();
                self.emit("json_files_updated", payload.clone(), ctx);
                self.respond_ok(id, json!({ "ok": true, "added": added, "json_files": payload["json_files"] }), ctx);
            }
            "get_preview" => {
                let kind = args.get(0).and_then(Value::as_str).unwrap_or("image");
                let path_str = args.get(1).and_then(Value::as_str).unwrap_or("");
                let p = Path::new(path_str);
                if !p.is_file() {
                    self.respond_err(id, format!("Preview file not found: {path_str}"), ctx);
                } else {
                    self.respond_ok(id, json!({ "ok": true, "kind": kind, "path": path_str }), ctx);
                }
            }
            "text_get_bootstrap" => {
                let mut fonts: Vec<Value> = Vec::new();
                #[cfg(windows)]
                {
                    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
                    let fonts_dir = PathBuf::from(win_dir).join("Fonts");
                    if let Ok(entries) = std::fs::read_dir(&fonts_dir) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            let is_font = p
                                .extension()
                                .and_then(|s| s.to_str())
                                .map(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
                                .unwrap_or(false);
                            if is_font {
                                let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("font").to_string();
                                fonts.push(json!({ "name": name, "label": name, "path": p.to_string_lossy() }));
                            }
                        }
                    }
                }
                fonts.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                self.respond_ok(
                    id,
                    json!({
                        "ok": true,
                        "scripts": [
                            { "key": "universal", "label": "Universal" },
                            { "key": "japanese", "label": "Japanese (Kana/Kanji)" },
                            { "key": "chinese", "label": "Chinese (Hanzi)" },
                            { "key": "korean", "label": "Korean (Hangul)" }
                        ],
                        "fonts": fonts,
                        "presets": [
                            { "id": "clean", "label": "Clean Solid" },
                            { "id": "bold", "label": "Bold Racing" }
                        ]
                    }),
                    ctx,
                );
            }
            "text_discover_fonts" => {
                let mut fonts: Vec<Value> = Vec::new();
                #[cfg(windows)]
                {
                    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
                    let fonts_dir = PathBuf::from(win_dir).join("Fonts");
                    if let Ok(entries) = std::fs::read_dir(&fonts_dir) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            let is_font = p
                                .extension()
                                .and_then(|s| s.to_str())
                                .map(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
                                .unwrap_or(false);
                            if is_font {
                                let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("font").to_string();
                                fonts.push(json!({ "name": name, "label": name, "path": p.to_string_lossy() }));
                            }
                        }
                    }
                }
                fonts.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                self.respond_ok(id, json!({ "ok": true, "fonts": fonts }), ctx);
            }
            "text_check_coverage" => {
                let txt = args
                    .get(0)
                    .and_then(|v| v.as_str().or_else(|| v.get("text").and_then(Value::as_str)))
                    .unwrap_or("");
                let font_path_str = args
                    .get(1)
                    .and_then(Value::as_str)
                    .or_else(|| args.get(0).and_then(|v| v.get("font_path").and_then(Value::as_str)))
                    .unwrap_or("");
                let scripts = decal_lab_core::text::detect_text_scripts(txt);
                let est = decal_lab_core::text::estimate_text_layers(txt, 14);
                let (ok, missing, message) = if !font_path_str.is_empty() && Path::new(font_path_str).is_file() {
                    match decal_lab_core::text::check_font_coverage(txt, Path::new(font_path_str)) {
                        Ok((all_ok, miss)) => {
                            let msg = if all_ok {
                                "All glyphs covered by selected font.".to_string()
                            } else {
                                let sample: String = miss.iter().take(12).collect();
                                format!("{} missing glyph(s): {sample}", miss.len())
                            };
                            (all_ok, miss.into_iter().map(|c| c.to_string()).collect::<Vec<_>>(), msg)
                        }
                        Err(e) => (false, Vec::new(), e),
                    }
                } else {
                    (true, Vec::new(), "No custom font selected; system fallback will be used.".to_string())
                };
                self.respond_ok(
                    id,
                    json!({
                        "ok": ok,
                        "message": message,
                        "scripts": scripts,
                        "missing": missing,
                        "estimated_layers": est.estimated_layers,
                        "over_fh6_limit": est.over_fh6_limit,
                    }),
                    ctx,
                );
            }
            "text_random_benchmark" => {
                let script = args.get(0).and_then(Value::as_str).unwrap_or("universal");
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                let sample = decal_lab_core::text::random_benchmark_text(script, seed);
                self.respond_ok(id, json!({ "ok": true, "text": sample, "script": script }), ctx);
            }
            "text_render_font_preview" => {
                let txt = args.get(0).and_then(Value::as_str).unwrap_or("");
                let font_path_str = args.get(1).and_then(Value::as_str).unwrap_or("");
                let font_size = args.get(2).and_then(Value::as_f64).unwrap_or(48.0) as f32;
                let color = parse_rgba_arg(args.get(3));
                let script = args.get(4).and_then(Value::as_str).unwrap_or("universal");
                let fp = if font_path_str.is_empty() { None } else { Some(Path::new(font_path_str)) };
                match decal_lab_core::text::render_text_png_data_url(txt, fp, script, font_size, color) {
                    Ok(data_url) => {
                        self.respond_ok(id, json!({ "ok": true, "data_url": data_url }), ctx);
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            "text_generate_typed" => {
                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let txt = payload.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                let font_path_str = payload.get("font_path").and_then(Value::as_str).unwrap_or("").to_string();
                let script = payload.get("script").and_then(Value::as_str).unwrap_or("universal").to_string();
                let color = parse_rgba_arg(payload.get("color"));
                if txt.trim().is_empty() {
                    self.respond_err(id, "Enter some text before generating.".to_string(), ctx);
                    return id;
                }
                let out_dir = self.paths.output_dir().join("text_vinyl");
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let out_path = out_dir.join(format!("text-{ts}.json"));
                let tx = self.tx.clone();
                let ctx_clone = ctx.clone();
                self.respond_ok(id, json!({ "ok": true, "queued": true }), ctx);
                thread::spawn(move || {
                    let fp = if font_path_str.is_empty() { None } else { Some(Path::new(&font_path_str)) };
                    match decal_lab_core::text::generate_text_geometry_json(&txt, fp, &script, color, &out_path) {
                        Ok((saved, count, preview_data_url)) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({ "line": format!("[text] generated {count} shapes -> {}", saved.display()) }),
                            });
                            let _ = tx.send(BackendMsg::Event {
                                event: "text_json_done".to_string(),
                                payload: json!({
                                    "ok": true,
                                    "path": saved.to_string_lossy(),
                                    "count": count,
                                    "preview_data_url": preview_data_url,
                                }),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "text_json_done".to_string(),
                                payload: json!({ "ok": false, "error": e }),
                            });
                        }
                    }
                    ctx_clone.request_repaint();
                });
            }
            "region_stop" => {
                self.cancel_flag.store(true, Ordering::SeqCst);
                self.pause_flag.store(false, Ordering::SeqCst);
                if let Ok(slot) = self.engine_cmd_tx.lock() {
                    if let Some(ref tx) = *slot {
                        let _ = tx.send(decal_lab_core::runner::RunnerCommand::Stop);
                    }
                }
                self.emit("log", json!({ "line": "[region] Stop requested…" }), ctx);
                if !self.generation_running.load(Ordering::SeqCst) {
                    let state_val = self.region_state.lock().unwrap_or_else(|e| e.into_inner()).to_json_value();
                    self.emit("region_done", json!({ "ok": true, "message": "Stopped", "state": state_val }), ctx);
                }
                self.respond_ok(id, json!({ "ok": true }), ctx);
            }
            "region_start_first_pass" => {
                let img_opt = self.region_state.lock().unwrap_or_else(|e| e.into_inner()).image_path.clone();
                let Some(img_path) = img_opt else {
                    self.respond_err(id, "Pick an image before starting First Pass.".to_string(), ctx);
                    return id;
                };
                if self.generation_running.swap(true, Ordering::SeqCst) {
                    self.respond_err(id, "Another generation job is already running.".to_string(), ctx);
                    return id;
                }
                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let profile_label = payload.get("profile_label").and_then(Value::as_str).unwrap_or("");
                let ini_path = {
                    let presets = embedded_assets::load_bundled_presets(&self.paths);
                    let map = presets
                        .iter()
                        .find(|p| !profile_label.is_empty() && p.label == profile_label)
                        .or_else(|| presets.first())
                        .map(|p| p.values.clone())
                        .unwrap_or_default();
                    let p = self.paths.data_root.join("runtime").join("settings").join("_region_first_pass.ini");
                    let _ = decal_lab_core::presets::write_ini_atomic(&p, &map);
                    p
                };

                self.cancel_flag.store(false, Ordering::SeqCst);
                self.pause_flag.store(false, Ordering::SeqCst);
                let out_base = self.paths.output_dir().join("region_paint").join("first_pass");
                let preview_path = self.paths.output_dir().join("region_paint").join("first_pass_preview.png");
                if let Some(parent) = out_base.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let engine_exe = self.engine_exe.clone();
                let tx = self.tx.clone();
                let ctx_clone = ctx.clone();
                let cancel = self.cancel_flag.clone();
                let pause = self.pause_flag.clone();
                let running = self.generation_running.clone();
                let cmd_slot = self.engine_cmd_tx.clone();
                let rs_arc = self.region_state.clone();
                let img_for_preview = img_path.clone();

                self.respond_ok(id, json!({ "ok": true, "started": true }), ctx);
                thread::spawn(move || {
                    let (cmd_tx, cmd_rx) = mpsc::channel();
                    let (evt_tx, evt_rx) = mpsc::channel();
                    *cmd_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(cmd_tx);
                    match decal_lab_core::runner::spawn_engine(
                        engine_exe,
                        img_path,
                        ini_path,
                        out_base.clone(),
                        preview_path,
                        None,
                        Some("auto".to_string()),
                        std::collections::HashMap::new(),
                        cancel,
                        pause,
                        cmd_rx,
                        evt_tx,
                    ) {
                        Ok(handle) => {
                            let mut finished_ok = false;
                            while let Ok(evt) = evt_rx.recv() {
                                match evt {
                                    RunnerEvent::Log(line) => {
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "log".to_string(),
                                            payload: json!({ "line": format!("[region] {line}") }),
                                        });
                                    }
                                    RunnerEvent::Progress { percent, text } => {
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "progress".to_string(),
                                            payload: json!({ "percent": percent, "text": text }),
                                        });
                                    }
                                    RunnerEvent::Preview(p) => {
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "region_preview".to_string(),
                                            payload: json!({ "path": p.to_string_lossy() }),
                                        });
                                    }
                                    RunnerEvent::Finished { ok, message } => {
                                        finished_ok = ok;
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "log".to_string(),
                                            payload: json!({ "line": format!("[region] {message}") }),
                                        });
                                        break;
                                    }
                                    _ => {}
                                }
                                ctx_clone.request_repaint();
                            }
                            let _ = handle.join();
                            *cmd_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            running.store(false, Ordering::SeqCst);
                            let json_path = out_base.with_extension("json");
                            if finished_ok && json_path.is_file() {
                                let layers = decal_lab_core::geometry::drawable_shape_count(&json_path);
                                let state_val = {
                                    let mut rs = rs_arc.lock().unwrap_or_else(|e| e.into_inner());
                                    rs.push_checkpoint("First Pass".to_string(), json_path, Some(img_for_preview), layers);
                                    rs.to_json_value()
                                };
                                let _ = tx.send(BackendMsg::Event {
                                    event: "region_done".to_string(),
                                    payload: json!({ "ok": true, "state": state_val }),
                                });
                            } else {
                                let state_val = rs_arc.lock().unwrap_or_else(|e| e.into_inner()).to_json_value();
                                let _ = tx.send(BackendMsg::Event {
                                    event: "region_done".to_string(),
                                    payload: json!({ "ok": false, "state": state_val }),
                                });
                            }
                        }
                        Err(e) => {
                            *cmd_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            running.store(false, Ordering::SeqCst);
                            let state_val = rs_arc.lock().unwrap_or_else(|e| e.into_inner()).to_json_value();
                            let _ = tx.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({ "line": format!("[region] {e}") }),
                            });
                            let _ = tx.send(BackendMsg::Event {
                                event: "region_done".to_string(),
                                payload: json!({ "ok": false, "error": e, "state": state_val }),
                            });
                        }
                    }
                    ctx_clone.request_repaint();
                });
            }
            "region_start_pass" => {
                let (img_opt, base_json_opt, pass_num) = {
                    let rs = self.region_state.lock().unwrap_or_else(|e| e.into_inner());
                    (rs.image_path.clone(), rs.current_json_path.clone(), rs.checkpoints.len() + 1)
                };
                let (Some(img_path), Some(base_json)) = (img_opt, base_json_opt) else {
                    self.respond_err(id, "Run First Pass before adding a Region Pass.".to_string(), ctx);
                    return id;
                };
                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let pts: Vec<[f32; 2]> = payload
                    .get("points")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|p| {
                                let a = p.as_array()?;
                                Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let Some((nx, ny, nw, nh)) = decal_lab_core::region::polygon_normalized_bbox(&pts) else {
                    self.respond_err(id, "Close a polygon with at least 3 vertices first.".to_string(), ctx);
                    return id;
                };
                if self.generation_running.swap(true, Ordering::SeqCst) {
                    self.respond_err(id, "Another generation job is already running.".to_string(), ctx);
                    return id;
                }
                let profile_label = payload.get("profile_label").and_then(Value::as_str).unwrap_or("");
                let pass_layers = payload
                    .get("layers")
                    .and_then(Value::as_u64)
                    .filter(|&n| n > 0);
                let ini_path = {
                    let presets = embedded_assets::load_bundled_presets(&self.paths);
                    let mut map = presets
                        .iter()
                        .find(|p| !profile_label.is_empty() && p.label == profile_label)
                        .or_else(|| presets.first())
                        .map(|p| p.values.clone())
                        .unwrap_or_default();
                    if let Some(layers) = pass_layers {
                        map.insert("stopAt".to_string(), layers.to_string());
                        if let Some(save_at) = map.get("saveAt").cloned() {
                            let filtered: Vec<String> = save_at
                                .split(',')
                                .filter_map(|s| s.trim().parse::<u64>().ok())
                                .filter(|&n| n < layers)
                                .map(|n| n.to_string())
                                .collect();
                            let mut checkpoints = filtered;
                            checkpoints.push(layers.to_string());
                            map.insert("saveAt".to_string(), checkpoints.join(","));
                        } else {
                            map.insert("saveAt".to_string(), layers.to_string());
                        }
                    }
                    let p = self.paths.data_root.join("runtime").join("settings").join("_region_pass.ini");
                    let _ = decal_lab_core::presets::write_ini_atomic(&p, &map);
                    p
                };
                let reg_dir = self.paths.output_dir().join("region_paint");
                let crop_png = reg_dir.join(format!("pass_{pass_num}_crop.png"));
                let crop_box = match decal_lab_core::region::crop_normalized_region(&img_path, nx, ny, nw, nh, &crop_png) {
                    Ok(b) => b,
                    Err(e) => {
                        self.generation_running.store(false, Ordering::SeqCst);
                        self.respond_err(id, e, ctx);
                        return id;
                    }
                };
                let out_base = reg_dir.join(format!("pass_{pass_num}_raw"));
                let preview_path = reg_dir.join(format!("pass_{pass_num}_preview.png"));
                let merged_json = reg_dir.join(format!("pass_{pass_num}_merged.json"));
                self.cancel_flag.store(false, Ordering::SeqCst);
                self.pause_flag.store(false, Ordering::SeqCst);
                let engine_exe = self.engine_exe.clone();
                let tx = self.tx.clone();
                let ctx_clone = ctx.clone();
                let cancel = self.cancel_flag.clone();
                let pause = self.pause_flag.clone();
                let running = self.generation_running.clone();
                let cmd_slot = self.engine_cmd_tx.clone();
                let rs_arc = self.region_state.clone();

                self.respond_ok(id, json!({ "ok": true, "started": true }), ctx);
                thread::spawn(move || {
                    let (cmd_tx, cmd_rx) = mpsc::channel();
                    let (evt_tx, evt_rx) = mpsc::channel();
                    *cmd_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(cmd_tx);
                    match decal_lab_core::runner::spawn_engine(
                        engine_exe,
                        crop_png.clone(),
                        ini_path,
                        out_base.clone(),
                        preview_path,
                        None,
                        Some("auto".to_string()),
                        std::collections::HashMap::new(),
                        cancel,
                        pause,
                        cmd_rx,
                        evt_tx,
                    ) {
                        Ok(handle) => {
                            let mut finished_ok = false;
                            while let Ok(evt) = evt_rx.recv() {
                                match evt {
                                    RunnerEvent::Log(line) => {
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "log".to_string(),
                                            payload: json!({ "line": format!("[region pass {pass_num}] {line}") }),
                                        });
                                    }
                                    RunnerEvent::Preview(p) => {
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "region_preview".to_string(),
                                            payload: json!({ "path": p.to_string_lossy() }),
                                        });
                                    }
                                    RunnerEvent::Finished { ok, .. } => {
                                        finished_ok = ok;
                                        break;
                                    }
                                    _ => {}
                                }
                                ctx_clone.request_repaint();
                            }
                            let _ = handle.join();
                            *cmd_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            running.store(false, Ordering::SeqCst);
                            let region_json = out_base.with_extension("json");
                            if finished_ok && region_json.is_file() {
                                match decal_lab_core::region::merge_region_shapes_into_json(
                                    &base_json,
                                    &region_json,
                                    crop_box,
                                    &merged_json,
                                ) {
                                    Ok(total_layers) => {
                                        let state_val = {
                                            let mut rs = rs_arc.lock().unwrap_or_else(|e| e.into_inner());
                                            rs.push_checkpoint(
                                                format!("Pass {pass_num}"),
                                                merged_json,
                                                Some(crop_png),
                                                total_layers,
                                            );
                                            rs.to_json_value()
                                        };
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "region_done".to_string(),
                                            payload: json!({ "ok": true, "state": state_val }),
                                        });
                                    }
                                    Err(e) => {
                                        let state_val = rs_arc.lock().unwrap_or_else(|e| e.into_inner()).to_json_value();
                                        let _ = tx.send(BackendMsg::Event {
                                            event: "region_done".to_string(),
                                            payload: json!({ "ok": false, "error": e, "state": state_val }),
                                        });
                                    }
                                }
                            } else {
                                let state_val = rs_arc.lock().unwrap_or_else(|e| e.into_inner()).to_json_value();
                                let _ = tx.send(BackendMsg::Event {
                                    event: "region_done".to_string(),
                                    payload: json!({ "ok": false, "state": state_val }),
                                });
                            }
                        }
                        Err(e) => {
                            *cmd_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            running.store(false, Ordering::SeqCst);
                            let state_val = rs_arc.lock().unwrap_or_else(|e| e.into_inner()).to_json_value();
                            let _ = tx.send(BackendMsg::Event {
                                event: "region_done".to_string(),
                                payload: json!({ "ok": false, "error": e, "state": state_val }),
                            });
                        }
                    }
                    ctx_clone.request_repaint();
                });
            }
            "start_auto_locate" => {
                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let game = payload.get("game").and_then(Value::as_str).unwrap_or("fh6").to_string();
                let pid_text = payload.get("pid_text").and_then(Value::as_str).unwrap_or("");
                let Some(pid) = decal_lab_core::native_mem::parse_pid_from_text(pid_text) else {
                    self.respond_err(id, "Select a valid running game process first.".to_string(), ctx);
                    return id;
                };
                let layer_count = payload
                    .get("layer_count")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse::<u64>().ok()))
                    .unwrap_or(0) as u32;
                let tx = self.tx.clone();
                let ctx_clone = ctx.clone();
                self.respond_ok(id, json!({ "ok": true, "started": true }), ctx);
                thread::spawn(move || {
                    match decal_lab_core::native_mem::locate_layer_table(pid, &game, layer_count) {
                        Ok(loc) => {
                            let c_addr = format!("0x{:x}", loc.count_address);
                            let t_addr = format!("0x{:x}", loc.table_address);
                            let _ = tx.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({ "line": format!("[auto-locate] found table={t_addr} count={c_addr} ({} layers)", loc.layer_count) }),
                            });
                            let _ = tx.send(BackendMsg::Event {
                                event: "auto_locate_done".to_string(),
                                payload: json!({
                                    "ok": true,
                                    "count_address": c_addr,
                                    "table_address": t_addr,
                                    "layer_count": loc.layer_count,
                                }),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "auto_locate_done".to_string(),
                                payload: json!({ "ok": false, "error": e }),
                            });
                        }
                    }
                    ctx_clone.request_repaint();
                });
            }
            "start_import" => {
                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let game = payload.get("game").and_then(Value::as_str).unwrap_or("fh6").to_string();
                let pid_text = payload.get("pid_text").and_then(Value::as_str).unwrap_or("");
                let Some(pid) = decal_lab_core::native_mem::parse_pid_from_text(pid_text) else {
                    self.respond_err(id, "Select a valid running game process first.".to_string(), ctx);
                    return id;
                };
                let layer_count = payload
                    .get("layer_count")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse::<u64>().ok()))
                    .unwrap_or(0) as u32;
                let selected_json = payload.get("selected_json").and_then(Value::as_str).unwrap_or("");
                let json_path = if !selected_json.is_empty() {
                    PathBuf::from(selected_json)
                } else if let Some(first) = self.json_files.first() {
                    first.clone()
                } else {
                    self.respond_err(id, "Add or select a geometry JSON file first.".to_string(), ctx);
                    return id;
                };
                let count_addr = payload.get("count_address").and_then(Value::as_str).and_then(decal_lab_core::native_mem::parse_hex_addr);
                let table_addr = payload.get("table_address").and_then(Value::as_str).and_then(decal_lab_core::native_mem::parse_hex_addr);
                let tx = self.tx.clone();
                let ctx_clone = ctx.clone();
                self.respond_ok(id, json!({ "ok": true, "started": true }), ctx);
                thread::spawn(move || {
                    match decal_lab_core::native_mem::import_json_into_fh6_layer_table(
                        pid,
                        &game,
                        layer_count,
                        &json_path,
                        count_addr,
                        table_addr,
                    ) {
                        Ok(written) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({ "line": format!("[import] wrote {written} layer(s) into {game} (PID {pid}).") }),
                            });
                            let _ = tx.send(BackendMsg::Event {
                                event: "status".to_string(),
                                payload: json!({ "label": format!("Imported {written} layers"), "state": "idle" }),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({ "line": format!("[import] {e}") }),
                            });
                            let _ = tx.send(BackendMsg::Event {
                                event: "status".to_string(),
                                payload: json!({ "label": "Import failed", "state": "failed" }),
                            });
                        }
                    }
                    ctx_clone.request_repaint();
                });
            }
            "start_full_shape_export" => {
                let payload = args.get(0).cloned().unwrap_or_else(|| json!({}));
                let pid_text = payload.get("pid_text").and_then(Value::as_str).unwrap_or("");
                let Some(pid) = decal_lab_core::native_mem::parse_pid_from_text(pid_text) else {
                    self.respond_err(id, "Select a valid running game process first.".to_string(), ctx);
                    return id;
                };
                let layer_count = payload
                    .get("layer_count")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse::<u64>().ok()))
                    .unwrap_or(0) as u32;
                let out_path_str = payload.get("output_path").and_then(Value::as_str).unwrap_or("");
                let out_path = if out_path_str.is_empty() {
                    self.paths.output_dir().join("full_shape").join(format!("fh6-export-{layer_count}.json"))
                } else {
                    PathBuf::from(out_path_str)
                };
                let tx = self.tx.clone();
                let ctx_clone = ctx.clone();
                let last_exp = self.last_exported_json.clone();
                self.respond_ok(id, json!({ "ok": true, "started": true }), ctx);
                thread::spawn(move || {
                    match decal_lab_core::native_mem::export_fh6_layer_table_to_json(pid, "fh6", layer_count, &out_path) {
                        Ok(count) => {
                            *last_exp.lock().unwrap_or_else(|e| e.into_inner()) = Some(out_path.clone());
                            let _ = tx.send(BackendMsg::Event {
                                event: "log".to_string(),
                                payload: json!({ "line": format!("[export] exported {count} shapes to {}", out_path.display()) }),
                            });
                            let _ = tx.send(BackendMsg::Event {
                                event: "export_done".to_string(),
                                payload: json!({
                                    "ok": true,
                                    "path": out_path.to_string_lossy(),
                                    "count": count,
                                }),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BackendMsg::Event {
                                event: "export_done".to_string(),
                                payload: json!({ "ok": false, "error": e }),
                            });
                        }
                    }
                    ctx_clone.request_repaint();
                });
            }
            "export_full_shape_report" => {
                let save_str = args.get(0).and_then(Value::as_str).unwrap_or("").trim();
                let out_path = if save_str.is_empty() {
                    self.paths.output_dir().join("full_shape").join("decal-lab-full-shape-report.zip")
                } else {
                    PathBuf::from(save_str)
                };
                let last_json = self.last_exported_json.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let summary = serde_json::to_vec_pretty(&json!({
                    "app": "Decal Lab",
                    "version": decal_lab_core::updater::APP_VERSION,
                    "last_exported_json": last_json.as_ref().map(|p| p.to_string_lossy()),
                    "output_dir": self.paths.output_dir().to_string_lossy(),
                }))
                .unwrap_or_default();
                let mut entries: Vec<(&str, Vec<u8>)> = vec![("summary.json", summary)];
                if let Some(p) = last_json {
                    if let Ok(bytes) = std::fs::read(&p) {
                        entries.push(("last_export.json", bytes));
                    }
                }
                let borrowed: Vec<(&str, &[u8])> = entries.iter().map(|(n, d)| (*n, d.as_slice())).collect();
                match decal_lab_core::native_mem::write_simple_zip(&out_path, &borrowed) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true, "path": out_path.to_string_lossy() }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
            }
            _ => {
                self.respond_err(
                    id,
                    format!("'{method}' is not yet ported in the standalone Rust binary."),
                    ctx,
                );
            }
        }
        id
    }
}

fn parse_rgba_arg(val: Option<&Value>) -> [u8; 4] {
    if let Some(arr) = val.and_then(Value::as_array) {
        if arr.len() >= 3 {
            return [
                arr[0].as_u64().unwrap_or(255) as u8,
                arr[1].as_u64().unwrap_or(255) as u8,
                arr[2].as_u64().unwrap_or(255) as u8,
                arr.get(3).and_then(Value::as_u64).unwrap_or(255) as u8,
            ];
        }
    }
    [255, 255, 255, 255]
}
