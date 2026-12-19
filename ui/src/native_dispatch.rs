//! Native-first hybrid dispatcher for Phase 1.
//!
//! Handles stateless and self-contained UI actions directly in Rust (`forza-painter-core`)
//! with zero Python round-trip, while unmigrated Phase 2-6 calls continue falling back to
//! `RpcClient` without breaking state synchronization.

use crate::rpc::BackendMsg;
use forza_painter_core::paths::AppPaths;
use serde_json::{json, Value};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const NATIVE_ID_BASE: u64 = 1_000_000_000;

pub struct NativeDispatcher {
    paths: AppPaths,
    tx: Sender<BackendMsg>,
    rx: Receiver<BackendMsg>,
    next_id: u64,
}

impl NativeDispatcher {
    pub fn new(paths: AppPaths) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            paths,
            tx,
            rx,
            next_id: NATIVE_ID_BASE,
        }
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

    /// Attempt to handle `method` natively in Rust.
    /// Returns `Some(id)` if handled natively (response queued on `self.rx`),
    /// or `None` if the caller should fall back to `RpcClient`.
    pub fn try_handle(&mut self, method: &str, args: &Value, ctx: &egui::Context) -> Option<u64> {
        match method {
            "open_url" => {
                let id = self.alloc_id();
                let url = args.get(0).and_then(Value::as_str).unwrap_or("");
                match forza_painter_core::system::open_url(url) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
                Some(id)
            }
            "open_output_folder" => {
                let id = self.alloc_id();
                match forza_painter_core::system::open_folder(&self.paths.output_dir()) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
                Some(id)
            }
            "open_preset_folder" => {
                let id = self.alloc_id();
                match forza_painter_core::system::open_folder(&self.paths.user_settings_dir()) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
                Some(id)
            }
            "refresh_processes" => {
                let id = self.alloc_id();
                let procs: Vec<Value> = forza_painter_core::system::list_game_processes()
                    .into_iter()
                    .map(|p| {
                        json!({
                            "pid": p.pid,
                            "profile": p.profile,
                            "label": p.label,
                        })
                    })
                    .collect();
                let is_admin = forza_painter_core::system::is_admin();
                self.emit("processes_updated", json!({ "processes": procs }), ctx);
                self.respond_ok(id, json!({ "ok": true, "is_admin": is_admin }), ctx);
                Some(id)
            }
            "refresh_gpu_devices" => {
                let id = self.alloc_id();
                let tx = self.tx.clone();
                let ctx_bg = ctx.clone();
                thread::spawn(move || {
                    let devices: Vec<Value> = forza_painter_core::gpu::list_gpu_devices(true)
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
                Some(id)
            }
            "set_ui_theme" => {
                let id = self.alloc_id();
                let raw = args.get(0).and_then(Value::as_str).unwrap_or("glass");
                let theme = if raw.trim().eq_ignore_ascii_case("oled") {
                    "oled"
                } else {
                    "glass"
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = forza_painter_core::prefs::load_ui_preferences(&prefs_path);
                prefs.ui_theme = theme.to_string();
                match forza_painter_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true, "ui_theme": theme }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
                Some(id)
            }
            "set_subject_focus_prefs" => {
                let id = self.alloc_id();
                let enabled = args.get(0).and_then(Value::as_bool).unwrap_or(false);
                let raw_mode = args.get(1).and_then(Value::as_str).unwrap_or("auto");
                let mode = if raw_mode.trim().eq_ignore_ascii_case("manual") {
                    "manual"
                } else {
                    "auto"
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = forza_painter_core::prefs::load_ui_preferences(&prefs_path);
                prefs.subject_focus_enabled = enabled;
                prefs.subject_detail_mode = mode.to_string();
                match forza_painter_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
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
                Some(id)
            }
            "compute_auto_subject_detail_api" => {
                let id = self.alloc_id();
                let empty = serde_json::Map::new();
                let settings = args
                    .get(0)
                    .and_then(Value::as_object)
                    .unwrap_or(&empty);
                let cov = args.get(1).and_then(Value::as_f64);
                let (fg, bg, ratio) =
                    forza_painter_core::subject::compute_auto_subject_detail(settings, cov);
                self.respond_ok(
                    id,
                    json!({
                        "subject_detail": fg,
                        "bg_detail": bg,
                        "ratio": ratio,
                    }),
                    ctx,
                );
                Some(id)
            }
            "set_glass_mode" => {
                let id = self.alloc_id();
                let raw = args.get(0).and_then(Value::as_str).unwrap_or("full");
                let mode = if raw.trim().eq_ignore_ascii_case("eco") {
                    "eco"
                } else {
                    "full"
                };
                let prefs_path = self.paths.preferences_path();
                let mut prefs = forza_painter_core::prefs::load_ui_preferences(&prefs_path);
                prefs.ui_glass_mode = mode.to_string();
                match forza_painter_core::prefs::save_ui_preferences_atomic(&prefs_path, &prefs) {
                    Ok(()) => self.respond_ok(id, json!({ "ok": true, "glass_mode": mode }), ctx),
                    Err(e) => self.respond_err(id, e, ctx),
                }
                Some(id)
            }
            "save_drawing_png" => {
                let ask_path = args.get(3).and_then(Value::as_bool).unwrap_or(false);
                if ask_path {
                    return None;
                }
                let id = self.alloc_id();
                let data_url = args.get(0).and_then(Value::as_str).unwrap_or("");
                let filename = args.get(1).and_then(Value::as_str);
                let add_to_generate = args.get(2).and_then(Value::as_bool).unwrap_or(false);
                match forza_painter_core::draw::save_drawing_png(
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
                        self.respond_ok(
                            id,
                            json!({
                                "ok": true,
                                "path": out_path.to_string_lossy(),
                                "name": name,
                                "add_to_generate": add_to_generate,
                            }),
                            ctx,
                        );
                    }
                    Err(e) => self.respond_err(id, e, ctx),
                }
                Some(id)
            }
            _ => None,
        }
    }
}
