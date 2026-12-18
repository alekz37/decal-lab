"""Thread-safe controller bridging the Liquid Glass web UI and Python backends."""

from __future__ import annotations

import base64
from collections import OrderedDict, deque
import ctypes
from datetime import datetime
import io
import json
import os
from pathlib import Path
import platform
import queue
import re
import shutil
import subprocess
import sys
import threading
import time
from typing import Any
import urllib.error
import webbrowser

import psutil

from app_config import (
    DETAILED_LOG_MEMORY_LIMIT,
    DETAILED_LOG_OUTPUT_LIMIT,
    FH6_AUTO_LOCATE_MAX_SECONDS,
    FH6_AUTO_LOCATE_TIMEOUT_SECONDS,
    FULL_SHAPE_ROOT,
    GENERATED_IMAGE_DIR,
    GENERATED_OUTPUT_DIR,
    MARKET_URL,
    MEMORY_SNAPSHOT_LIMIT_MB,
    PROBE_DIR,
    SESSION_PATH,
    UPDATE_CHANGELOG_URL,
    UPDATE_RELEASE_URL,
    UPDATE_VERSION_URL,
)
from app_paths import DATA_ROOT, ROOT, USER_OUTPUT_ROOT
from crop_tools import crop_geometry_json_file, crop_image_file
from game_profiles import PROFILES
from geometry_json import ShapeType, normalize_geometry_payload
import self_updater
from generator_backend import (
    CUSTOM_SETTINGS_DIR,
    GENERATOR_ENGINE_LEGACY,
    GENERATOR_ENGINE_TURBO,
    GENERATOR_EXE,
    GENERATOR_JSON_SCAN_SECONDS,
    GENERATOR_POLL_SLEEP_SECONDS,
    GENERATOR_PREVIEW_SCAN_SECONDS,
    SettingProfile,
    SETTING_KEYS,
    USER_SETTINGS_DIR,
    best_geometry_jsons,
    build_generator_command,
    build_generator_env,
    final_output_json,
    generated_jsons,
    generated_preview_files,
    generator_output_base,
    generator_preview_path,
    load_settings,
    parse_settings,
    prepare_generation_copies,
    preprocess_input_image,
    resolve_generator_exe,
    turbo_generator_available,
    write_custom_settings,
    write_user_settings_preset,
)
from gpu_devices import device_env_overrides, find_device, list_gpu_devices
from i18n import TEXT, tr
from preprocess.subject_auto import compute_auto_subject_detail, resolve_subject_detail_values
from preprocess.subject_mask import (
    detect_subject_mask as detect_subject_mask_file,
    reset_subject_mask as reset_subject_mask_file,
    resolve_effective_subject_mask,
    save_edited_subject_mask,
)
from ui_preferences import (
    SUPPORTED_UI_GLASS_MODES,
    SUPPORTED_UI_LANGUAGES,
    SUPPORTED_UI_THEMES,
    load_ui_preferences,
    save_ui_preferences,
)
from utils import drop_duplicate_image_names, is_duplicate_image_name
from ui_bridge.draw_mixin import DrawMixin
from ui_bridge.export_mixin import ExportMixin
from ui_bridge.region_mixin import RegionPaintMixin
from ui_bridge.text_mixin import TextVinylMixin
from version import APP_DISPLAY_NAME, __version__, app_title


_PREVIEW_CACHE_LIMIT = 24
_PREVIEW_BOUNDS = (720, 720)


def _is_generation_stopped(ctrl: Any) -> bool:
    cancel = getattr(ctrl, "generation_cancel_event", None)
    return ctrl.shutdown_event.is_set() or (cancel is not None and cancel.is_set())


def _resolve_job_subject_focus(
    ctrl: Any,
    source_image: Path,
    working_image: Path,
    setting: dict[str, Any],
    subject_focus: dict[str, Any] | None,
    *,
    prefix: str = "",
) -> tuple[str | None, float | None, float | None]:
    subject_mask_path: str | None = None
    subject_detail: float | None = None
    bg_detail: float | None = None
    if ctrl.selected_engine_key == GENERATOR_ENGINE_TURBO and subject_focus and subject_focus.get("enabled"):
        mask_source = source_image if source_image.is_file() else working_image
        try:
            mask_info = resolve_effective_subject_mask(mask_source)
            if mask_info.get("ok"):
                subject_mask_path = str(mask_info["mask_path"])
                eff_values = setting.get("values") or parse_settings(setting["path"])
                resolved = resolve_subject_detail_values(
                    subject_focus,
                    eff_values,
                    mask_coverage=mask_info.get("coverage"),
                )
                subject_detail = float(resolved["subject_detail"])
                bg_detail = float(resolved["bg_detail"])
                ctrl._log_line(
                    f"{prefix}Subject Focus: mode={resolved['mode']} "
                    f"mask={mask_info.get('method', 'auto')} "
                    f"subject={subject_detail:.2f} bg={bg_detail:.2f}"
                )
            else:
                ctrl._log_line(f"{prefix}Subject Focus skipped: {mask_info.get('error', 'mask error')}")
        except Exception as exc:
            ctrl._log_line(f"{prefix}Subject Focus skipped due to error: {exc}")
    return subject_mask_path, subject_detail, bg_detail


def _record_generated_json_output(
    ctrl: Any,
    source_image: Path,
    final_json: Path,
    final_before: tuple[int, int] | None,
    *,
    prefix: str = "",
    emit_outputs: bool = False,
) -> bool:
    try:
        stat = final_json.stat()
    except OSError:
        ctrl._log_line(f"{prefix}Generator finished but no JSON output was found.")
        return False
    if final_before is not None and (stat.st_mtime_ns, stat.st_size) == final_before:
        ctrl._log_line(f"{prefix}Generator finished but no JSON output was updated.")
        return False

    outputs_payload: dict[str, Any] | None = None
    with ctrl.outputs_lock:
        if final_json not in ctrl.outputs:
            ctrl.outputs.append(final_json)
        if final_json not in ctrl.json_files:
            ctrl.json_files.append(final_json)
        if emit_outputs:
            outputs_payload = {
                "json_files": [{"path": str(p), "name": p.name} for p in ctrl.json_files],
                "outputs": [{"path": str(p), "name": p.name} for p in ctrl.outputs],
            }
    if outputs_payload is not None:
        ctrl._emit("outputs_updated", outputs_payload)
    ctrl._log_line(f"{prefix}Generated: {final_json}")

    preview_files = generated_preview_files(source_image)
    if preview_files:
        ctrl._emit_preview("image", preview_files[0], force_refresh=True)
    else:
        ctrl._emit_preview("json", final_json, force_refresh=True)
    return True


def _app_helpers():
    """Import non-Tkinter helper functions from ``app`` without circular startup."""
    import app as app_module

    return app_module


def _is_windows_admin() -> bool:
    if os.name != "nt":
        return False
    try:
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except Exception:
        return False


def _merged_translations(lang: str) -> dict[str, str]:
    base = dict(TEXT.get("en", {}))
    if lang in TEXT:
        base.update(TEXT[lang])
    return base


def _serialize_setting(item: dict[str, Any]) -> dict[str, Any]:
    return {
        "label": str(item.get("label") or ""),
        "description": str(item.get("description") or ""),
        "path": str(item.get("path") or ""),
        "values": dict(item.get("values") or {}),
    }


def _serialize_device(device) -> dict[str, Any]:
    return {
        "key": device.key,
        "label": device.label,
        "vendor": device.vendor,
        "vendor_kind": device.vendor_kind,
        "can_be_forced": bool(device.can_be_forced),
    }


class LiquidGlassController(DrawMixin, RegionPaintMixin, TextVinylMixin, ExportMixin):
    """JS-API controller powering the Liquid Glass desktop UI."""

    def __init__(self, initial_images: list[str] | None = None) -> None:
        app_mod = _app_helpers()
        app_mod.ensure_dirs()
        self._window = None
        self._ui_prefs = load_ui_preferences()
        saved_lang = str(self._ui_prefs.get("ui_language") or "")
        self.lang = saved_lang if saved_lang in SUPPORTED_UI_LANGUAGES else "en"
        glass_mode = str(self._ui_prefs.get("ui_glass_mode") or "full")
        self.glass_mode = glass_mode if glass_mode in SUPPORTED_UI_GLASS_MODES else "full"
        ui_theme = str(self._ui_prefs.get("ui_theme") or "glass")
        self.ui_theme = ui_theme if ui_theme in SUPPORTED_UI_THEMES else "glass"
        self.subject_focus_enabled = bool(self._ui_prefs.get("subject_focus_enabled", False))
        sf_mode = str(self._ui_prefs.get("subject_detail_mode") or "auto").strip().lower()
        self.subject_detail_mode = "manual" if sf_mode == "manual" else "auto"

        pref_engine = str(self._ui_prefs.get("generator_engine") or GENERATOR_ENGINE_TURBO)
        self.selected_engine_key = (
            pref_engine
            if (pref_engine == GENERATOR_ENGINE_LEGACY or turbo_generator_available())
            else GENERATOR_ENGINE_LEGACY
        )
        self.settings: list[SettingProfile] = []
        self.selected_profile_label = ""
        self._reload_settings()

        self.images: list[Path] = drop_duplicate_image_names(
            Path(p) for p in (initial_images or []) if Path(p).exists()
        )
        self.outputs: list[Path] = []
        self.json_files: list[Path] = []
        self.processes: list[dict[str, Any]] = []

        self.selected_gpu_key = str(self._ui_prefs.get("generator_gpu_device") or "")
        self.gpu_devices: list[Any] = []
        self.gpu_scan_done = False
        try:
            self.parallel_jobs = max(
                1,
                min(
                    app_mod.MAX_PARALLEL_GENERATIONS,
                    int(self._ui_prefs.get("generator_parallel_jobs") or 1),
                ),
            )
        except (TypeError, ValueError):
            self.parallel_jobs = 1

        self.selected_game = "fh6"
        self.selected_pid_label = ""
        self.layer_count = ""
        self.count_address = ""
        self.table_address = ""

        self.shutdown_event = threading.Event()
        self.generation_cancel_event = threading.Event()
        self.closed = False
        self.active_processes: set[subprocess.Popen] = set()
        self.process_lock = threading.Lock()
        self.generation_lock = threading.Lock()
        self.generation_running = False
        self.generation_thread: threading.Thread | None = None
        self.current_generator_procs: set[subprocess.Popen] = set()
        self.outputs_lock = threading.Lock()
        self._game_io_lock = threading.Lock()
        self._game_io_running = False

        self.eta_samples: deque[tuple[int, float]] = deque(maxlen=app_mod.ETA_MAX_PROGRESS_SAMPLES)
        self.eta_display_time: float | None = None
        self.eta_smoothed_seconds_per_layer: float | None = None
        self.eta_display_remaining: float | None = None
        self.eta_max_layer_seen: int | None = None
        self.eta_recycle_notice_active = False

        self.detailed_log_lock = threading.Lock()
        self.detailed_log_lines: deque[str] = deque()
        self.detailed_log_chars = 0
        self.log_history: deque[str] = deque(maxlen=400)
        self._preview_cache: OrderedDict[tuple[str, str], str] = OrderedDict()
        self._preview_cache_lock = threading.Lock()

        self.update_state: dict[str, Any] = {"status": "checking", "current": __version__, "release_url": UPDATE_RELEASE_URL}
        self.update_check_started = False
        self.update_in_progress = False
        self.update_lock = threading.Lock()

        self._init_region_state()
        self._init_text_state()
        self._init_export_state()

        for image_path in list(self.images):
            self._load_existing_output_json_for_image(image_path, emit_log=False)
        self.processes = app_mod.game_processes()
        if self.processes:
            self.selected_pid_label = self.processes[0]["label"]
            self.selected_game = self.processes[0]["profile"]

        self._log_line(
            tr(self.lang, "runtime_location").format(
                runtime=DATA_ROOT / "runtime",
                probe=PROBE_DIR.parent,
            )
        )

    # ------------------------------------------------------------------
    # Window & Event Dispatch
    # ------------------------------------------------------------------
    def attach_window(self, window: Any) -> None:
        self._window = window

    def toggle_fullscreen(self) -> dict[str, Any]:
        if self._window is None:
            return {"ok": False}
        try:
            self._window.toggle_fullscreen()
            return {"ok": True}
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

    def _emit(self, event_name: str, payload: Any) -> None:
        if self._window is None or self.closed:
            return
        try:
            script = f"window.__fpEvent && window.__fpEvent({json.dumps(event_name)}, {json.dumps(payload)})"
            self._window.evaluate_js(script)
        except Exception:
            pass

    def _log_line(self, message: str) -> None:
        timestamp = datetime.now().strftime("%H:%M:%S.%f")[:-3]
        formatted = f"[{timestamp}] {message}"
        self._record_detail(f"UI: {message}")
        with self.detailed_log_lock:
            self.log_history.append(formatted)
        self._emit("log", {"line": formatted})

    def _record_detail(self, message: str) -> None:
        timestamp = datetime.now().strftime("%H:%M:%S.%f")[:-3]
        entry = f"[{timestamp}] {str(message).rstrip()}"
        with self.detailed_log_lock:
            self.detailed_log_lines.append(entry)
            self.detailed_log_chars += len(entry) + 1
            while self.detailed_log_chars > DETAILED_LOG_MEMORY_LIMIT and self.detailed_log_lines:
                removed = self.detailed_log_lines.popleft()
                self.detailed_log_chars -= len(removed) + 1

    # ------------------------------------------------------------------
    # Bootstrap & Preferences
    # ------------------------------------------------------------------
    def get_initial_state(self) -> dict[str, Any]:
        app_mod = _app_helpers()
        turbo_ok = turbo_generator_available()
        engines = [
            {
                "key": GENERATOR_ENGINE_TURBO,
                "label": tr(self.lang, "generator_engine_turbo"),
                "available": turbo_ok,
            },
            {
                "key": GENERATOR_ENGINE_LEGACY,
                "label": tr(self.lang, "generator_engine_legacy"),
                "available": True,
            },
        ]
        return {
            "title": app_title(),
            "display_name": APP_DISPLAY_NAME,
            "version": __version__,
            "lang": self.lang,
            "languages": [{"name": k, "code": v} for k, v in app_mod.LANGUAGES.items()],
            "translations": _merged_translations(self.lang),
            "glass_mode": self.glass_mode,
            "ui_theme": self.ui_theme,
            "is_admin": _is_windows_admin(),
            "settings": [_serialize_setting(s) for s in self.settings],
            "selected_profile_label": self.selected_profile_label,
            "engines": engines,
            "selected_engine": self.selected_engine_key,
            "subject_focus_enabled": self.subject_focus_enabled,
            "subject_detail_mode": self.subject_detail_mode,
            "selected_gpu_key": self.selected_gpu_key,
            "gpu_devices": [_serialize_device(d) for d in self.gpu_devices],
            "gpu_scan_done": self.gpu_scan_done,
            "parallel_jobs": self.parallel_jobs,
            "max_parallel_jobs": app_mod.MAX_PARALLEL_GENERATIONS,
            "game_profiles": list(PROFILES.keys()),
            "selected_game": self.selected_game,
            "selected_pid": self.selected_pid_label,
            "processes": self.processes,
            "images": [{"path": str(p), "name": p.name} for p in self.images],
            **self._initial_outputs_snapshot(),
            "generation_running": self.generation_running,
            "market_url": MARKET_URL,
            "release_url": UPDATE_RELEASE_URL,
            "update_state": self.update_state,
            "logs": self._initial_logs_snapshot(),
        }

    def _initial_outputs_snapshot(self) -> dict[str, Any]:
        with self.outputs_lock:
            return {
                "json_files": [{"path": str(p), "name": p.name} for p in self.json_files],
                "outputs": [{"path": str(p), "name": p.name} for p in self.outputs],
            }

    def _initial_logs_snapshot(self) -> list[str]:
        with self.detailed_log_lock:
            return list(self.log_history)

    def start_background_checks(self) -> dict[str, Any]:
        self_updater.cleanup_stale_updates()
        self.refresh_gpu_devices()
        self.check_updates()
        return {"ok": True}

    def set_language(self, lang_code: str) -> dict[str, Any]:
        code = str(lang_code or "en").strip()
        if code not in SUPPORTED_UI_LANGUAGES:
            code = "en"
        self.lang = code
        prefs = load_ui_preferences()
        if prefs.get("ui_language") != code:
            prefs["ui_language"] = code
            save_ui_preferences(prefs)
        return {
            "lang": self.lang,
            "translations": _merged_translations(self.lang),
        }

    def set_glass_mode(self, mode: str) -> dict[str, Any]:
        normalized = str(mode or "full").strip().lower()
        if normalized not in SUPPORTED_UI_GLASS_MODES:
            normalized = "full"
        self.glass_mode = normalized
        prefs = load_ui_preferences()
        if prefs.get("ui_glass_mode") != normalized:
            prefs["ui_glass_mode"] = normalized
            save_ui_preferences(prefs)
        return {"glass_mode": self.glass_mode}

    def set_ui_theme(self, theme: str) -> dict[str, Any]:
        normalized = str(theme or "glass").strip().lower()
        if normalized not in SUPPORTED_UI_THEMES:
            normalized = "glass"
        self.ui_theme = normalized
        prefs = load_ui_preferences()
        if prefs.get("ui_theme") != normalized:
            prefs["ui_theme"] = normalized
            save_ui_preferences(prefs)
        return {"ui_theme": self.ui_theme}

    def _store_generation_preferences(self) -> None:
        prefs = load_ui_preferences()
        prefs["generator_gpu_device"] = self.selected_gpu_key
        prefs["generator_engine"] = self.selected_engine_key
        prefs["generator_parallel_jobs"] = self.parallel_jobs
        save_ui_preferences(prefs)

    def set_engine(self, engine_key: str) -> dict[str, Any]:
        key = str(engine_key or GENERATOR_ENGINE_LEGACY).strip().lower()
        if key == GENERATOR_ENGINE_TURBO and turbo_generator_available():
            self.selected_engine_key = GENERATOR_ENGINE_TURBO
        else:
            if key == GENERATOR_ENGINE_TURBO and not turbo_generator_available():
                self._log_line(tr(self.lang, "generator_engine_fallback_log"))
            self.selected_engine_key = GENERATOR_ENGINE_LEGACY
        self._store_generation_preferences()
        serialized = self._reload_settings()
        return {
            "selected_engine": self.selected_engine_key,
            "settings": serialized,
            "selected_profile_label": self.selected_profile_label,
        }

    def set_gpu_device(self, gpu_key: str) -> dict[str, Any]:
        self.selected_gpu_key = str(gpu_key or "")
        self._store_generation_preferences()
        device = find_device(self.selected_gpu_key, self.gpu_devices)
        self._log_line(self._gpu_selection_message(device))
        return {"selected_gpu_key": self.selected_gpu_key}

    def set_parallel_jobs(self, jobs: int) -> dict[str, Any]:
        app_mod = _app_helpers()
        try:
            value = int(jobs)
        except (TypeError, ValueError):
            value = 1
        self.parallel_jobs = max(1, min(app_mod.MAX_PARALLEL_GENERATIONS, value))
        self._store_generation_preferences()
        if self.parallel_jobs > 1:
            self._log_line(tr(self.lang, "parallel_jobs_selected").format(jobs=self.parallel_jobs))
        else:
            self._log_line(tr(self.lang, "parallel_jobs_off"))
        return {"parallel_jobs": self.parallel_jobs}

    # ------------------------------------------------------------------
    # Process, GPU & Update Helpers
    # ------------------------------------------------------------------
    def refresh_processes(self) -> dict[str, Any]:
        app_mod = _app_helpers()
        self.processes = app_mod.game_processes()
        if self.processes:
            matched = next(
                (p for p in self.processes if p["label"] == self.selected_pid_label),
                None,
            )
            if matched is None:
                matched = self.processes[0]
                self.selected_pid_label = matched["label"]
            self.selected_game = matched["profile"]
        else:
            self.selected_pid_label = ""
        payload = {
            "processes": self.processes,
            "selected_pid": self.selected_pid_label,
            "selected_game": self.selected_game,
        }
        self._emit("processes_updated", payload)
        return payload

    def refresh_gpu_devices(self) -> dict[str, Any]:
        def _worker():
            devices = list_gpu_devices(refresh=True)
            self.gpu_devices = list(devices)
            self.gpu_scan_done = True
            if self.selected_gpu_key and not find_device(self.selected_gpu_key, self.gpu_devices):
                self.selected_gpu_key = ""
                self._store_generation_preferences()
                self._log_line(tr(self.lang, "gpu_device_missing"))
            self._emit(
                "gpu_devices_updated",
                {
                    "gpu_devices": [_serialize_device(d) for d in self.gpu_devices],
                    "selected_gpu_key": self.selected_gpu_key,
                    "gpu_scan_done": True,
                },
            )

        threading.Thread(target=_worker, daemon=True).start()
        return {"started": True}

    def check_updates(self, force: bool = False) -> dict[str, Any]:
        if self.closed:
            return {"started": False, "update_state": self.update_state}
        with self.update_lock:
            if self.update_in_progress:
                return {"started": False, "update_state": self.update_state}
            if not force and self.update_check_started:
                return {"started": False, "update_state": self.update_state}
            self.update_check_started = True
            if force:
                self.update_state = {
                    "status": "checking",
                    "current": __version__,
                    "release_url": UPDATE_RELEASE_URL,
                }
                self._emit("update_status", self.update_state)

        def _worker():
            info = self_updater.check_github_update(current_version=__version__)
            payload = info.to_dict()
            with self.update_lock:
                if self.update_in_progress:
                    return
                self.update_state = payload
            if info.status == "available":
                self._log_line(f"New version available: v{info.latest} (current v{info.current})")
            elif info.status == "failed":
                self._record_detail(f"Update check failed: {info.error}")
            else:
                self._record_detail(f"Update check OK: latest={info.latest or __version__}")
            self._emit("update_status", {**payload, "auto_open": not force and info.status == "available"})

        threading.Thread(target=_worker, daemon=True).start()
        return {"started": True}

    def install_update(self) -> dict[str, Any]:
        if self.closed:
            return {"ok": False, "error": "Application is closing."}
        with self.generation_lock:
            gen_busy = self.generation_running
        if gen_busy or getattr(self, "region_running", False):
            msg = tr(self.lang, "update_busy_generation")
            self._log_line(msg)
            return {"ok": False, "error": msg}

        with self.update_lock:
            if self.update_in_progress:
                return {"ok": False, "error": "Update is already in progress."}
            st = dict(self.update_state or {})
            if st.get("status") != "available":
                return {"ok": False, "error": "No update is currently available."}
            if not st.get("can_auto_install"):
                return {"ok": False, "error": "Automatic install is unavailable for this release."}
            self.update_in_progress = True

        info = self_updater.UpdateInfo(
            status=str(st.get("status") or "available"),
            current=str(st.get("current") or __version__),
            latest=str(st.get("latest") or ""),
            changelog=str(st.get("changelog") or ""),
            release_url=str(st.get("release_url") or UPDATE_RELEASE_URL),
            asset_name=str(st.get("asset_name") or ""),
            asset_url=str(st.get("asset_url") or ""),
            asset_size=int(st.get("asset_size") or 0),
            asset_sha256=str(st.get("asset_sha256") or ""),
            install_mode=str(st.get("install_mode") or self_updater.detect_install_mode()),
            can_auto_install=bool(st.get("can_auto_install")),
            source=str(st.get("source") or ""),
        )

        def _worker():
            def _on_status(progress: dict[str, Any]) -> None:
                merged = {
                    **info.to_dict(),
                    **progress,
                }
                with self.update_lock:
                    self.update_state = merged
                self._emit("update_status", merged)

            try:
                self._log_line(f"Installing update v{info.latest} ({info.install_mode})...")
                self_updater.install_and_restart(info, on_status=_on_status)
                self._log_line(f"Update v{info.latest} staged. Restarting application...")
                time.sleep(0.45)
                self.shutdown()
                if self._window is not None:
                    fallback_exit = threading.Timer(2.5, os._exit, args=(0,))
                    fallback_exit.daemon = True
                    fallback_exit.start()
                    try:
                        self._window.destroy()
                    except Exception:
                        os._exit(0)
                else:
                    os._exit(0)
            except Exception as exc:
                err_payload = {
                    **info.to_dict(),
                    "status": "failed",
                    "error": str(exc),
                }
                with self.update_lock:
                    self.update_in_progress = False
                    self.update_state = err_payload
                self._log_line(f"Update failed: {exc}")
                self._emit("update_status", err_payload)

        threading.Thread(target=_worker, daemon=True).start()
        return {"ok": True}

    def open_url(self, url: str) -> dict[str, Any]:
        target = str(url or "").strip()
        if target.startswith(("https://", "http://")):
            webbrowser.open(target)
            return {"ok": True}
        return {"ok": False}

    def _gpu_selection_message(self, device) -> str:
        if device is None:
            return tr(self.lang, "gpu_device_auto_log")
        if device.can_be_forced:
            return tr(self.lang, "gpu_device_forced").format(device=device.label)
        return tr(self.lang, "gpu_device_unsupported").format(
            device=device.label, vendor=device.vendor or device.vendor_kind
        )

    def _generator_env(self) -> dict[str, str]:
        device = find_device(self.selected_gpu_key, self.gpu_devices)
        self._log_line(self._gpu_selection_message(device))
        return build_generator_env(device_env_overrides(device, self.gpu_devices))

    # ------------------------------------------------------------------
    # File Lists (Images & JSON) + Preview Rendering
    # ------------------------------------------------------------------
    def _file_dialog_open(self, allow_multiple: bool, file_types: tuple[str, ...]) -> list[str]:
        if self._window is None:
            return []
        import webview

        dialog_type = webview.FileDialog.OPEN if hasattr(webview, "FileDialog") else webview.OPEN_DIALOG
        result = self._window.create_file_dialog(
            dialog_type,
            allow_multiple=allow_multiple,
            file_types=file_types,
        )
        return [str(p) for p in result] if result else []

    def _file_dialog_save(self, directory: str, filename: str, file_types: tuple[str, ...]) -> str | None:
        if self._window is None:
            return None
        import webview

        dialog_type = webview.FileDialog.SAVE if hasattr(webview, "FileDialog") else webview.SAVE_DIALOG
        result = self._window.create_file_dialog(
            dialog_type,
            directory=directory,
            save_filename=filename,
            file_types=file_types,
        )
        if not result:
            return None
        if isinstance(result, (list, tuple)):
            return str(result[0]) if result else None
        return str(result)

    def pick_images(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            True,
            ("Images (*.png;*.jpg;*.jpeg;*.bmp)", "All files (*.*)"),
        )
        return self.add_image_paths(paths)

    def add_image_paths(self, paths: list[str]) -> dict[str, Any]:
        added_paths: list[Path] = []
        rejected_paths: list[Path] = []
        for raw in paths or []:
            path = Path(raw)
            if not path.exists() or not path.is_file():
                continue
            if path in self.images:
                continue
            if is_duplicate_image_name(path, self.images):
                rejected_paths.append(path)
                continue
            self.images.append(path)
            added_paths.append(path)
            self._load_existing_output_json_for_image(path, emit_log=True)

        warning = ""
        if rejected_paths:
            names = ", ".join(dict.fromkeys(p.name for p in rejected_paths))
            warning = tr(self.lang, "duplicate_image_rejected").format(names=names)
            self._log_line(warning)
        if added_paths and any(final_output_json(p) is not None for p in added_paths):
            self._log_line(tr(self.lang, "cannot_resume_checkpoint"))

        with self.outputs_lock:
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
        return {
            "images": [{"path": str(p), "name": p.name} for p in self.images],
            "json_files": json_files_payload,
            "added": [str(p) for p in added_paths],
            "warning": warning,
        }

    def remove_image(self, path_str: str) -> dict[str, Any]:
        target = Path(path_str)
        self.images = [p for p in self.images if p != target]
        return {"images": [{"path": str(p), "name": p.name} for p in self.images]}

    def pick_json_files(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            True,
            ("Geometry JSON (*.json)", "All files (*.*)"),
        )
        return self.add_json_paths(paths)

    def add_json_paths(self, paths: list[str]) -> dict[str, Any]:
        added: list[Path] = []
        with self.outputs_lock:
            for raw in paths or []:
                path = Path(raw)
                if path.exists() and path.is_file() and path.suffix.lower() == ".json":
                    if path not in self.json_files:
                        self.json_files.append(path)
                        added.append(path)
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
        return {
            "json_files": json_files_payload,
            "added": [str(p) for p in added],
        }

    def remove_json(self, path_str: str) -> dict[str, Any]:
        target = Path(path_str)
        with self.outputs_lock:
            self.json_files = [p for p in self.json_files if p != target]
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
        return {"json_files": json_files_payload}

    def crop_image(
        self,
        path_str: str,
        x: int,
        y: int,
        w: int,
        h: int,
        replace_in_queue: bool = False,
    ) -> dict[str, Any]:
        try:
            res = crop_image_file(path_str, x, y, w, h)
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

        out_path = Path(res["output_path"])
        src_path = Path(path_str)
        if replace_in_queue and src_path in self.images:
            remaining = [p for p in self.images if p != src_path]
            if is_duplicate_image_name(out_path, remaining):
                warning = tr(self.lang, "duplicate_image_rejected").format(names=out_path.name)
                self._log_line(warning)
                with self.outputs_lock:
                    json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
                payload = {
                    "images": [{"path": str(p), "name": p.name} for p in self.images],
                    "json_files": json_files_payload,
                    "added": [],
                    "warning": warning,
                }
            else:
                self.images = [out_path if p == src_path else p for p in self.images]
                with self.outputs_lock:
                    json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
                payload = {
                    "images": [{"path": str(p), "name": p.name} for p in self.images],
                    "json_files": json_files_payload,
                    "added": [str(out_path)],
                }
        else:
            payload = self.add_image_paths([str(out_path)])
        self._emit("images_updated", payload)
        self._log_line(f"Cropped image: {out_path.name} ({res['width']}×{res['height']})")
        return {**res, **payload}

    def crop_json(
        self,
        path_str: str,
        x: int,
        y: int,
        w: int,
        h: int,
        mode: str = "mask_edge",
        add_to_import: bool = True,
    ) -> dict[str, Any]:
        try:
            res = crop_geometry_json_file(path_str, x, y, w, h, mode=mode)
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

        out_path = str(res["output_path"])
        with self.outputs_lock:
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
        payload: dict[str, Any] = {
            "json_files": json_files_payload,
            "added": [],
        }
        if add_to_import:
            payload = self.add_json_paths([out_path])
            if out_path not in payload.get("added", []):
                payload["added"] = [out_path]
            self._emit("json_files_updated", payload)

        tmpl = res.get("recommended_template")
        tmpl_msg = f"{tmpl} template" if tmpl else ">3000 layers (exceeds single FH6 group limit)"
        self._log_line(
            f"Cropped JSON: {res['name']} ({res['width']}×{res['height']}) — "
            f"{res['after_layers']} drawable layers (+{res['boundary_mask_layers']} FH6 masks = "
            f"{res['total_fh6_layers']} total, recommended: {tmpl_msg})"
        )
        return {**res, **payload}

    def use_generated_outputs(self) -> dict[str, Any]:
        added = 0
        with self.outputs_lock:
            outputs_count = len(self.outputs)
            for path in self.outputs:
                if path.exists() and path not in self.json_files:
                    self.json_files.append(path)
                    added += 1
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
        self._log_line(f"Added {outputs_count} generated JSON file(s) to import list.")
        return {
            "json_files": json_files_payload,
            "added_count": added,
        }

    def _add_json_paths(self, paths: list[Path]) -> int:
        added = 0
        best = best_geometry_jsons(paths)
        with self.outputs_lock:
            for output in best:
                output = Path(output)
                if output not in self.outputs:
                    self.outputs.append(output)
                if output not in self.json_files:
                    self.json_files.append(output)
                    added += 1
        return added

    def _load_existing_output_json_for_image(self, image_path: Path, emit_log: bool = True) -> int:
        final = final_output_json(image_path)
        if final is None:
            return 0
        added = self._add_json_paths([final])
        if added and emit_log:
            self._log_line(tr(self.lang, "existing_final_json_found").format(image=Path(image_path).name))
        return added

    def get_preview(self, kind: str, path_str: str, force_refresh: bool = False) -> dict[str, Any]:
        path = Path(path_str)
        if not path.exists():
            return {"ok": False, "error": "File not found"}
        try:
            stat = path.stat()
            cache_key = (kind, f"{path.resolve()}:{stat.st_mtime_ns}:{stat.st_size}")
        except OSError:
            cache_key = (kind, str(path))

        if not force_refresh:
            with self._preview_cache_lock:
                cached = self._preview_cache.get(cache_key)
                if cached:
                    self._preview_cache.move_to_end(cache_key)
                    return {"ok": True, "data_url": cached, "kind": kind, "path": str(path)}

        app_mod = _app_helpers()
        png_bytes = (
            app_mod.render_geometry_json(path, _PREVIEW_BOUNDS)
            if kind == "json"
            else app_mod.render_source_image(path, _PREVIEW_BOUNDS)
        )
        if not png_bytes:
            return {"ok": False, "error": tr(self.lang, "preview_unavailable")}
        data_url = "data:image/png;base64," + base64.b64encode(png_bytes).decode("ascii")
        with self._preview_cache_lock:
            self._preview_cache[cache_key] = data_url
            while len(self._preview_cache) > _PREVIEW_CACHE_LIMIT:
                self._preview_cache.popitem(last=False)
        return {"ok": True, "data_url": data_url, "kind": kind, "path": str(path)}

    def _encode_highres_image_rgba(self, path: Path, max_dim: int = 2048) -> tuple[str, int, int] | None:
        app_mod = _app_helpers()
        loaded = app_mod.load_pillow()
        if not loaded:
            return None
        Image, _ImageDraw = loaded
        try:
            from PIL import ImageOps
            with Image.open(path) as img:
                img = ImageOps.exif_transpose(img)
                rgba = img.convert("RGBA")
                orig_w, orig_h = rgba.size
                if max(orig_w, orig_h) > max_dim:
                    scale = max_dim / float(max(orig_w, orig_h))
                    nw = max(1, int(round(orig_w * scale)))
                    nh = max(1, int(round(orig_h * scale)))
                    rgba = rgba.resize((nw, nh), Image.Resampling.LANCZOS)
                buf = io.BytesIO()
                rgba.save(buf, format="PNG")
                data_url = "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode("ascii")
                return data_url, orig_w, orig_h
        except Exception:
            return None

    def get_ingame_preview_data(self, kind: str, path_str: str) -> dict[str, Any]:
        path = Path(path_str)
        if not path.exists() or not path.is_file():
            return {"ok": False, "error": "File not found"}

        app_mod = _app_helpers()
        if kind == "json":
            try:
                raw_payload = json.loads(path.read_text(encoding="utf-8"))
            except Exception:
                raw_payload = None

            if raw_payload is not None and not app_mod.is_typecode_payload(raw_payload):
                try:
                    data = normalize_geometry_payload(raw_payload)
                    shapes = data["shapes"]
                    width = max(1, int(shapes[0]["data"][2]))
                    height = max(1, int(shapes[0]["data"][3]))
                    bg_raw = [int(v) for v in shapes[0]["color"]]
                    background = bg_raw if len(bg_raw) == 4 else (bg_raw + [255])[:4]
                    compact_shapes: list[list[float | int]] = []
                    for shape in shapes[1:]:
                        color = [int(v) for v in shape.get("color", [])]
                        if len(color) == 4 and color[3] <= 0:
                            continue
                        r, g, b = color[0], color[1], color[2]
                        a = color[3] if len(color) == 4 else 255
                        shape_type = int(shape.get("type", 0))
                        coords = shape.get("data", [])
                        if shape_type == int(ShapeType.RECTANGLE) and len(coords) >= 4:
                            x, y, w, h = [float(v) for v in coords[:4]]
                            compact_shapes.append([int(ShapeType.RECTANGLE), r, g, b, a, x, y, w, h])
                        elif shape_type in (
                            int(ShapeType.ROTATED_RECTANGLE),
                            int(ShapeType.ROTATED_TRIANGLE),
                            int(ShapeType.ROTATED_ELLIPSE),
                            int(ShapeType.HALF_CIRCLE),
                            int(ShapeType.RIGHT_TRIANGLE),
                            int(ShapeType.QUARTER_CIRCLE),
                            int(ShapeType.CONCAVE_CORNER),
                            int(ShapeType.QUARTER_ARC),
                            int(ShapeType.RADIAL_GRADIENT),
                            int(ShapeType.LINEAR_GRADIENT),
                        ) and len(coords) >= 5:
                            x, y, w, h, rot_deg = [float(v) for v in coords[:5]]
                            entry: list[float | int] = [shape_type, r, g, b, a, x, y, w, h, rot_deg]
                            if len(coords) >= 6 and abs(float(coords[5])) >= 1e-4 and shape_type not in (int(ShapeType.ROTATED_ELLIPSE), int(ShapeType.RADIAL_GRADIENT)):
                                entry.append(round(float(coords[5]), 4))
                            compact_shapes.append(entry)
                    return {
                        "ok": True,
                        "mode": "vector",
                        "kind": "json",
                        "path": str(path),
                        "name": path.name,
                        "width": width,
                        "height": height,
                        "background": background,
                        "layer_count": len(compact_shapes),
                        "shapes": compact_shapes,
                    }
                except Exception:
                    pass

            png_bytes = app_mod.render_geometry_json(path, (2048, 2048))
            if not png_bytes:
                return {"ok": False, "error": tr(self.lang, "preview_unavailable")}
            w, h = 0, 0
            if raw_payload is not None and app_mod.is_typecode_payload(raw_payload):
                bounds = app_mod.typecode_canvas_bounds(raw_payload)
                if bounds is not None:
                    w, h = bounds[2], bounds[3]
            if w <= 0 or h <= 0:
                loaded = app_mod.load_pillow()
                if loaded:
                    Image, _ImageDraw = loaded
                    try:
                        with Image.open(io.BytesIO(png_bytes)) as img:
                            w, h = img.size
                    except Exception:
                        pass
            layer_count = 0
            if isinstance(raw_payload, dict) and isinstance(raw_payload.get("shapes"), list):
                layer_count = len(raw_payload["shapes"])
            data_url = "data:image/png;base64," + base64.b64encode(png_bytes).decode("ascii")
            return {
                "ok": True,
                "mode": "raster",
                "kind": "json",
                "path": str(path),
                "name": path.name,
                "data_url": data_url,
                "width": w,
                "height": h,
                "layer_count": layer_count,
            }

        encoded = self._encode_highres_image_rgba(path, max_dim=2048)
        if encoded is not None:
            data_url, w, h = encoded
        else:
            png_bytes = app_mod.render_source_image(path, (2048, 2048))
            if not png_bytes:
                return {"ok": False, "error": tr(self.lang, "preview_unavailable")}
            data_url = "data:image/png;base64," + base64.b64encode(png_bytes).decode("ascii")
            w, h = 0, 0
        linked = final_output_json(path)
        return {
            "ok": True,
            "mode": "raster",
            "kind": "image",
            "path": str(path),
            "name": path.name,
            "data_url": data_url,
            "width": w,
            "height": h,
            "linked_json": str(linked) if linked else None,
        }

    def pick_preview_file(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            False,
            (
                "Vinyl JSON & Images (*.json;*.png;*.jpg;*.jpeg;*.bmp)",
                "Geometry JSON (*.json)",
                "Images (*.png;*.jpg;*.jpeg;*.bmp)",
                "All files (*.*)",
            ),
        )
        if not paths:
            return {"ok": False}
        path = Path(paths[0])
        if not path.exists() or not path.is_file():
            return {"ok": False}
        kind = "json" if path.suffix.lower() == ".json" else "image"
        return {"ok": True, "kind": kind, "path": str(path)}

    # ------------------------------------------------------------------
    # Presets
    # ------------------------------------------------------------------
    def _selected_setting(self, profile_label: str | None = None) -> dict[str, Any] | None:
        target = profile_label or self.selected_profile_label
        for item in self.settings:
            if item["label"] == target:
                return item
        return self.settings[0] if self.settings else None

    def _default_profile_label(self) -> str:
        if not self.settings:
            return ""
        if self.selected_engine_key == GENERATOR_ENGINE_TURBO:
            for item in self.settings:
                if "balanced" in item["path"].stem.lower():
                    return item["label"]
            return self.settings[min(1, len(self.settings) - 1)]["label"]
        return self.settings[min(2, len(self.settings) - 1)]["label"]

    def _reload_settings(self, preferred_path: Path | None = None) -> list[dict[str, Any]]:
        self.settings = load_settings(engine=self.selected_engine_key)
        selected = None
        if preferred_path is not None:
            try:
                pref_resolved = Path(preferred_path).resolve()
                for item in self.settings:
                    if item["path"].resolve() == pref_resolved:
                        selected = item["label"]
                        break
            except OSError:
                pass
        if selected is None and self.settings:
            selected = self._default_profile_label()
        self.selected_profile_label = selected or ""
        return [_serialize_setting(s) for s in self.settings]

    def import_preset_file(self) -> dict[str, Any]:
        paths = self._file_dialog_open(False, ("INI settings (*.ini)", "All files (*.*)"))
        if not paths:
            return {"ok": False}
        source = Path(paths[0])
        if not source.exists():
            return {"ok": False}
        USER_SETTINGS_DIR.mkdir(parents=True, exist_ok=True)
        stem, suffix = source.stem, source.suffix or ".ini"
        dest = USER_SETTINGS_DIR / f"{stem}{suffix}"
        index = 2
        while dest.exists():
            dest = USER_SETTINGS_DIR / f"{stem} ({index}){suffix}"
            index += 1
        try:
            shutil.copy2(source, dest)
        except OSError as exc:
            self._log_line(f"Failed to import preset {source}: {exc}")
            return {"ok": False, "error": str(exc)}
        serialized = self._reload_settings(preferred_path=dest)
        self._log_line(tr(self.lang, "imported_presets").format(count=1))
        return {"ok": True, "settings": serialized, "selected_profile_label": self.selected_profile_label}

    def open_preset_folder(self) -> dict[str, Any]:
        USER_SETTINGS_DIR.mkdir(parents=True, exist_ok=True)
        os.startfile(USER_SETTINGS_DIR)
        return {"ok": True}

    def save_custom_preset(self, filename: str, profile_label: str, custom_values: dict[str, Any]) -> dict[str, Any]:
        setting = self._selected_setting(profile_label)
        if not setting:
            return {"ok": False, "error": "No quality profile selected."}
        USER_SETTINGS_DIR.mkdir(parents=True, exist_ok=True)
        clean_name = re.sub(r"[^A-Za-z0-9_.\- ]+", "", str(filename or "")).strip()
        if not clean_name:
            clean_name = f"user-preset-{datetime.now().strftime('%Y%m%d-%H%M%S')}"
        if not clean_name.lower().endswith(".ini"):
            clean_name += ".ini"
        output = USER_SETTINGS_DIR / clean_name
        values = {
            "stopAt": str(custom_values.get("stopAt") or "3000"),
            "maxResolution": str(custom_values.get("maxResolution") or "1200"),
            "randomSamples": str(custom_values.get("randomSamples") or "3000"),
            "mutatedSamples": str(custom_values.get("mutatedSamples") or "1000"),
            "saveAt": str(custom_values.get("saveAt") or custom_values.get("stopAt") or "3000"),
            "preprocessMode": str(custom_values.get("preprocessMode") or "none"),
        }
        for key in SETTING_KEYS:
            if key in values:
                continue
            raw_val = custom_values.get(key)
            if raw_val is not None:
                text_val = str(raw_val).strip()
                if text_val:
                    values[key] = text_val
        try:
            saved_path = write_user_settings_preset(setting, values, output)
        except OSError as exc:
            self._log_line(f"Failed to save preset: {exc}")
            return {"ok": False, "error": str(exc)}
        serialized = self._reload_settings(preferred_path=saved_path)
        self._log_line(tr(self.lang, "saved_preset").format(path=saved_path))
        return {"ok": True, "settings": serialized, "selected_profile_label": self.selected_profile_label}

    def open_output_folder(self) -> dict[str, Any]:
        folder = None
        with self.outputs_lock:
            if self.outputs:
                folder = self.outputs[-1].parent
        if folder is None and GENERATED_OUTPUT_DIR.exists():
            folder = GENERATED_OUTPUT_DIR
        elif folder is None and self.images:
            folder = self.images[-1].parent
        if folder and folder.exists():
            os.startfile(folder)
            return {"ok": True}
        return {"ok": False}

    # ------------------------------------------------------------------
    # Process Management Helpers
    # ------------------------------------------------------------------
    def _popen_registered(self, cmd: list[Any], **kwargs) -> subprocess.Popen | None:
        with self.process_lock:
            if self.shutdown_event.is_set() or self.closed:
                return None
            proc = subprocess.Popen(cmd, **kwargs)
            self.active_processes.add(proc)
            return proc

    def _unregister_process(self, proc: subprocess.Popen) -> None:
        with self.process_lock:
            self.active_processes.discard(proc)

    def _register_generator_proc(self, proc: subprocess.Popen) -> None:
        already_stopped = False
        with self.generation_lock:
            if _is_generation_stopped(self):
                already_stopped = True
            else:
                self.current_generator_procs.add(proc)
        if already_stopped:
            self._terminate_process(proc)

    def _unregister_generator_proc(self, proc: subprocess.Popen) -> None:
        with self.generation_lock:
            self.current_generator_procs.discard(proc)

    def _terminate_process(self, proc: subprocess.Popen) -> None:
        if proc.poll() is not None:
            return
        try:
            if os.name == "nt":
                subprocess.run(
                    ["taskkill", "/PID", str(proc.pid), "/T", "/F"],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    creationflags=subprocess.CREATE_NO_WINDOW,
                    timeout=5,
                )
            else:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass

    def _terminate_active_processes(self) -> None:
        with self.process_lock:
            processes = list(self.active_processes)
        for proc in processes:
            self._terminate_process(proc)

    def shutdown(self) -> None:
        self.closed = True
        self.shutdown_event.set()
        self.region_stop_event.set()
        region_lock = getattr(self, "_region_lock", None)
        if region_lock is not None:
            with region_lock:
                region_proc = self.region_proc
        else:
            region_proc = self.region_proc
        if region_proc is not None:
            self._terminate_process(region_proc)
        self._terminate_active_processes()

    # ------------------------------------------------------------------
    # Generation Execution & ETA
    # ------------------------------------------------------------------
    def _reset_generation_eta(self) -> None:
        self.eta_samples.clear()
        self.eta_display_time = None
        self.eta_smoothed_seconds_per_layer = None
        self.eta_display_remaining = None
        self.eta_max_layer_seen = None
        self.eta_recycle_notice_active = False

    def _format_remaining_time(self, seconds: float) -> str:
        seconds_int = max(0, int(round(seconds)))
        hours, remainder = divmod(seconds_int, 3600)
        minutes, secs = divmod(remainder, 60)
        suffix = {"zh": "剩余", "zh-tw": "剩餘", "ko": "남음"}.get(self.lang, "left")
        if hours:
            return f"{hours}h {minutes:02d}m {suffix}"
        if minutes:
            return f"{minutes}m {secs:02d}s {suffix}"
        return f"{secs}s {suffix}"

    def _progress_with_eta(self, friendly: str) -> tuple[str | None, dict[str, Any] | None]:
        app_mod = _app_helpers()
        match = re.match(r"Generated layer\s+(\d+)/(\d+)", friendly)
        if not match:
            return friendly, None
        current = int(match.group(1))
        total = int(match.group(2))
        pct = min(100.0, max(0.0, (current / max(1, total)) * 100.0))
        now = time.time()
        if self.eta_max_layer_seen is not None and current <= self.eta_max_layer_seen:
            if current < self.eta_max_layer_seen and not self.eta_recycle_notice_active:
                self.eta_recycle_notice_active = True
                return (
                    tr(self.lang, "generator_recycled_layers").format(
                        max_layer=self.eta_max_layer_seen, total=total
                    ),
                    {"percent": pct, "current": current, "total": total, "text": friendly},
                )
            return None, None
        self.eta_max_layer_seen = current
        self.eta_recycle_notice_active = False
        self.eta_samples.append((current, now))
        while len(self.eta_samples) > 1 and now - self.eta_samples[0][1] > app_mod.ETA_MAX_HISTORY_SECONDS:
            self.eta_samples.popleft()

        remaining_layers = max(0, total - current)
        if remaining_layers == 0:
            self.eta_display_remaining = 0
            self.eta_display_time = now
            eta_time = datetime.fromtimestamp(now).strftime("%H:%M:%S")
            text = f"{friendly} | ETA {eta_time} ({self._format_remaining_time(0)})"
            return text, {"percent": 100.0, "current": current, "total": total, "text": text}

        if len(self.eta_samples) < 2:
            return friendly, {"percent": pct, "current": current, "total": total, "text": friendly}

        start_layer, start_time = self.eta_samples[0]
        for sample_layer, sample_time in self.eta_samples:
            if now - sample_time <= app_mod.ETA_WINDOW_SECONDS:
                start_layer, start_time = sample_layer, sample_time
                break
        layer_delta = current - start_layer
        elapsed_seconds = now - start_time
        if layer_delta < app_mod.ETA_MIN_WINDOW_LAYERS or elapsed_seconds < app_mod.ETA_MIN_WINDOW_SECONDS:
            start_layer, start_time = self.eta_samples[0]
            layer_delta = current - start_layer
            elapsed_seconds = now - start_time
            if layer_delta < app_mod.ETA_MIN_WINDOW_LAYERS or elapsed_seconds < app_mod.ETA_MIN_WINDOW_SECONDS:
                return friendly, {"percent": pct, "current": current, "total": total, "text": friendly}

        seconds_per_layer = elapsed_seconds / layer_delta
        self.eta_smoothed_seconds_per_layer = seconds_per_layer
        measured_remaining = seconds_per_layer * remaining_layers
        if self.eta_display_remaining is None:
            self.eta_display_remaining = measured_remaining
        else:
            elapsed_since = now - self.eta_display_time if self.eta_display_time is not None else 0
            expected = max(0.0, self.eta_display_remaining - elapsed_since)
            if measured_remaining < expected * 0.65 or measured_remaining > expected * 1.6:
                self.eta_display_remaining = measured_remaining
            else:
                self.eta_display_remaining = expected * 0.35 + measured_remaining * 0.65
        self.eta_display_time = now
        eta_time = datetime.fromtimestamp(now + self.eta_display_remaining).strftime("%H:%M:%S")
        text = f"{friendly} | ETA {eta_time} ({self._format_remaining_time(self.eta_display_remaining)})"
        return text, {"percent": pct, "current": current, "total": total, "text": text}

    def _friendly_generator_line(self, line: str) -> str | None:
        text = (line or "").strip()
        if not text:
            return None
        progress = re.match(r"\[(\d+)/(\d+)\]\s+(.*)", text)
        if progress:
            current, total, detail = progress.groups()
            if detail.startswith("Added "):
                return f"Generated layer {current}/{total}"
            if detail.startswith("Recycled ") or detail.startswith("Post-pass color polish"):
                return text
            if "Saved geometry checkpoint" in detail:
                return f"Saved JSON checkpoint {current}/{total}"
            if "Saved preview snapshot" in detail:
                return f"Updated preview {current}/{total}"
            return None
        for prefix in ("Loaded image:", "Settings:", "OpenCL: Selected device", "Scoring mode:"):
            if text.startswith(prefix):
                return text
        if text == "FINISHED":
            return text
        if any(tok in text.lower() for tok in ("error", "failed", "panic")):
            return text
        return None

    def _emit_generator_message(self, friendly: str | None, last_msg: str | None, prefix: str, track_eta: bool) -> str | None:
        if not friendly or friendly == last_msg:
            return last_msg
        if friendly.startswith("Generated layer "):
            if not track_eta:
                self._log_line(f"{prefix}{friendly}")
                return friendly
            msg, progress_payload = self._progress_with_eta(friendly)
            if not msg:
                return last_msg
            if progress_payload:
                self._emit("progress", progress_payload)
            self._log_line(msg)
            return friendly
        if friendly == "FINISHED" and track_eta:
            self._emit("progress", {"percent": 100.0, "text": friendly})
        self._log_line(f"{prefix}{friendly}")
        return friendly

    # ------------------------------------------------------------------
    # Turbo Subject Focus
    # ------------------------------------------------------------------
    def set_subject_focus_prefs(self, enabled: bool, mode: str = "auto") -> dict[str, Any]:
        self.subject_focus_enabled = bool(enabled)
        norm_mode = "manual" if str(mode or "auto").strip().lower() == "manual" else "auto"
        self.subject_detail_mode = norm_mode
        prefs = load_ui_preferences()
        prefs["subject_focus_enabled"] = self.subject_focus_enabled
        prefs["subject_detail_mode"] = self.subject_detail_mode
        save_ui_preferences(prefs)
        return {
            "subject_focus_enabled": self.subject_focus_enabled,
            "subject_detail_mode": self.subject_detail_mode,
        }

    def detect_subject_mask(self, image_path: str, force_redetect: bool = False) -> dict[str, Any]:
        target = Path(image_path) if image_path else (self.images[0] if self.images else None)
        if target is None:
            return {"ok": False, "error": "No image selected."}
        try:
            return resolve_effective_subject_mask(target) if not force_redetect else detect_subject_mask_file(
                target, force_redetect=True
            )
        except Exception as exc:
            self._log_line(f"Subject detection error: {exc}")
            return {"ok": False, "error": str(exc)}

    def save_subject_mask_edits(
        self, image_path: str, mask_png_base64: str, feather_px: int = 4
    ) -> dict[str, Any]:
        target = Path(image_path) if image_path else (self.images[0] if self.images else None)
        if target is None:
            return {"ok": False, "error": "No image selected."}
        try:
            return save_edited_subject_mask(target, mask_png_base64, feather_px=feather_px)
        except Exception as exc:
            self._log_line(f"Failed to save subject mask edits: {exc}")
            return {"ok": False, "error": str(exc)}

    def reset_subject_mask(self, image_path: str) -> dict[str, Any]:
        target = Path(image_path) if image_path else (self.images[0] if self.images else None)
        if target is None:
            return {"ok": False, "error": "No image selected."}
        try:
            return reset_subject_mask_file(target)
        except Exception as exc:
            self._log_line(f"Failed to reset subject mask: {exc}")
            return {"ok": False, "error": str(exc)}

    def compute_auto_subject_detail_api(
        self, settings: dict[str, Any] | None = None, mask_coverage: float | None = None
    ) -> dict[str, Any]:
        return compute_auto_subject_detail(settings, mask_coverage=mask_coverage)

    def start_generate(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        with self.generation_lock:
            if self.generation_running:
                self._log_line("Generation is already running.")
                return {"ok": False, "error": "Generation is already running."}
            self.generation_running = True

        try:
            if not self.images:
                with self.generation_lock:
                    self.generation_running = False
                self._log_line("No images selected.")
                return {"ok": False, "error": "No images selected."}

            profile_label = str(payload.get("profile_label") or self.selected_profile_label)
            self.selected_profile_label = profile_label
            base_setting = self._selected_setting(profile_label)
            if not base_setting:
                with self.generation_lock:
                    self.generation_running = False
                self._log_line("No quality profile selected.")
                return {"ok": False, "error": "No quality profile selected."}

            if payload.get("use_custom"):
                custom_vals = dict(payload.get("custom_values") or {})
                if not custom_vals.get("saveAt") and custom_vals.get("stopAt"):
                    custom_vals["saveAt"] = custom_vals["stopAt"]
                setting = write_custom_settings(base_setting, custom_vals)
            else:
                setting = base_setting

            subject_focus = dict(payload.get("subject_focus") or {}) if isinstance(payload.get("subject_focus"), dict) else None

            generator_exe = resolve_generator_exe(self.selected_engine_key)
            if not generator_exe.exists():
                with self.generation_lock:
                    self.generation_running = False
                self._log_line(f"Missing generator: {generator_exe}")
                return {"ok": False, "error": f"Missing generator: {generator_exe}"}

            self.generation_cancel_event.clear()
            self._reset_generation_eta()
            self._emit("progress", {"percent": 0.0, "text": ""})
            self._emit("status", {"state": "running", "label": tr(self.lang, "running"), "generation_running": True})
            jobs = max(1, min(self.parallel_jobs, len(self.images)))
            worker_kwargs = {"subject_focus": subject_focus} if subject_focus is not None else {}
            worker = threading.Thread(
                target=self._generate_worker,
                args=(setting, jobs),
                kwargs=worker_kwargs,
                daemon=True,
            )
            with self.generation_lock:
                self.generation_thread = worker
            worker.start()
            return {"ok": True}
        except Exception as exc:
            with self.generation_lock:
                self.generation_running = False
                self.generation_thread = None
            self._log_line(f"Failed to start generation: {exc}")
            return {"ok": False, "error": str(exc)}

    def stop_generate(self) -> dict[str, Any]:
        with self.generation_lock:
            if not self.generation_running:
                self._log_line(tr(self.lang, "no_generation_running"))
                self._emit("status", {"state": "stopped", "label": tr(self.lang, "stopped"), "generation_running": False})
                return {"ok": False}
            self.generation_cancel_event.set()
            procs = list(self.current_generator_procs)
            worker_alive = self.generation_thread is not None and self.generation_thread.is_alive()
            if not worker_alive:
                self.generation_running = False
        self._log_line(tr(self.lang, "stopping_generation"))
        for proc in procs:
            self._terminate_process(proc)
        if worker_alive:
            self._emit(
                "status",
                {
                    "state": "stopping",
                    "label": tr(self.lang, "stopping_generation"),
                    "generation_running": True,
                },
            )
        else:
            self._emit("status", {"state": "stopped", "label": tr(self.lang, "stopped"), "generation_running": False})
        return {"ok": True}

    def _generate_worker(
        self,
        setting: dict[str, Any],
        jobs: int,
        subject_focus: dict[str, Any] | None = None,
    ) -> None:
        final_status: dict[str, Any] = {
            "state": "failed",
            "label": tr(self.lang, "failed"),
            "generation_running": False,
        }
        outputs_payload: dict[str, Any] | None = None
        try:
            self._log_line(f"Selected profile: {setting['path'].name}")
            generator_env = self._generator_env()
            images = list(self.images)
            jobs = max(1, min(jobs, len(images)))
            if jobs > 1:
                self._log_line(tr(self.lang, "parallel_jobs_active").format(jobs=jobs, images=len(images)))
                outcome = self._run_parallel_generations(
                    images, setting, generator_env, jobs, subject_focus=subject_focus
                )
            else:
                outcome = self._run_sequential_generations(
                    images, setting, generator_env, subject_focus=subject_focus
                )
            if outcome == "stopped":
                final_status = {"state": "stopped", "label": tr(self.lang, "stopped"), "generation_running": False}
            elif outcome == "failed":
                final_status = {"state": "failed", "label": tr(self.lang, "failed"), "generation_running": False}
            else:
                with self.outputs_lock:
                    outputs_payload = {
                        "json_files": [{"path": str(p), "name": p.name} for p in self.json_files],
                        "outputs": [{"path": str(p), "name": p.name} for p in self.outputs],
                    }
                final_status = {"state": "done", "label": tr(self.lang, "done"), "generation_running": False}
        except Exception as exc:
            self._log_line(f"Generator failed: {exc}")
            final_status = {"state": "failed", "label": tr(self.lang, "failed"), "generation_running": False}
        finally:
            with self.generation_lock:
                self.generation_running = False
                if self.generation_thread is threading.current_thread():
                    self.generation_thread = None
            if outputs_payload is not None:
                self._emit("outputs_updated", outputs_payload)
            self._emit("status", final_status)

    def _run_sequential_generations(
        self,
        images: list[Path],
        setting: dict[str, Any],
        generator_env: dict[str, str],
        subject_focus: dict[str, Any] | None = None,
    ) -> str:
        if (
            self.selected_engine_key == GENERATOR_ENGINE_TURBO
            and len(images) > 1
            and turbo_generator_available()
        ):
            return self._run_turbo_batch_generations(
                images,
                setting,
                generator_env,
                subject_focus=subject_focus,
            )
        for image_path in images:
            if _is_generation_stopped(self):
                return "stopped"
            self._reset_generation_eta()
            run_kwargs = {"subject_focus": subject_focus} if subject_focus is not None else {}
            outcome = self._run_one_generation(
                image_path, setting, generator_env, **run_kwargs
            )
            if outcome != "done":
                return outcome
        return "done"

    def _run_turbo_batch_generations(
        self,
        images: list[Path],
        setting: dict[str, Any],
        generator_env: dict[str, str],
        subject_focus: dict[str, Any] | None = None,
    ) -> str:
        manifest_jobs: list[dict[str, Any]] = []
        job_states: list[dict[str, Any]] = []

        for idx, image_path in enumerate(images):
            if _is_generation_stopped(self):
                return "stopped"
            source_image = Path(image_path)
            working_image = self._prepare_generation_paths(source_image)
            input_image = preprocess_input_image(working_image, setting)
            if input_image != working_image:
                self._log_line(f"Preprocessed image: {input_image}")

            subject_mask_path, subject_detail, bg_detail = _resolve_job_subject_focus(
                self,
                source_image,
                working_image,
                setting,
                subject_focus,
                prefix="",
            )

            final_json = Path(f"{generator_output_base(source_image)}.json")
            try:
                final_stat = final_json.stat()
                final_before = (final_stat.st_mtime_ns, final_stat.st_size)
            except OSError:
                final_before = None

            preview_path = generator_preview_path(source_image)
            if preview_path.exists():
                try:
                    preview_path.unlink()
                except OSError:
                    pass

            job_entry: dict[str, Any] = {
                "id": str(idx),
                "image": str(input_image),
                "settings": str(setting["path"]),
                "output": str(generator_output_base(source_image)),
                "preview": str(preview_path),
            }
            if subject_mask_path is not None:
                job_entry["subject_mask"] = subject_mask_path
                if subject_detail is not None:
                    job_entry["subject_detail"] = round(float(subject_detail), 2)
                if bg_detail is not None:
                    job_entry["bg_detail"] = round(float(bg_detail), 2)

            manifest_jobs.append(job_entry)
            job_states.append(
                {
                    "source_image": source_image,
                    "final_json": final_json,
                    "final_before": final_before,
                }
            )

        CUSTOM_SETTINGS_DIR.mkdir(parents=True, exist_ok=True)
        manifest_path = CUSTOM_SETTINGS_DIR / f"batch_manifest_{os.getpid()}_{int(time.time() * 1000)}.json"
        manifest_path.write_text(json.dumps({"jobs": manifest_jobs}, indent=2), encoding="utf-8")

        try:
            exe_path = resolve_generator_exe(self.selected_engine_key)
            cmd = [str(exe_path), "-batch-manifest", str(manifest_path)]
            flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
            self._record_detail(f"GENERATOR COMMAND: {subprocess.list2cmdline(cmd)}")
            self._log_line(
                f"Running GPU batch generator ({len(job_states)} images) with {setting['path'].name}"
            )
            if _is_generation_stopped(self):
                return "stopped"

            DATA_ROOT.mkdir(parents=True, exist_ok=True)
            proc = self._popen_registered(
                cmd,
                cwd=DATA_ROOT,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                bufsize=1,
                text=True,
                encoding="utf-8",
                errors="replace",
                creationflags=flags,
                env=generator_env,
            )
            if proc is None:
                return "stopped"
            self._register_generator_proc(proc)

            active_idx: int | None = None
            completed_indices: set[int] = set()
            failed_job = False
            last_preview_sig: tuple[int, int] | None = None
            last_generator_message = None
            last_progress_emit = 0.0
            pending_layer_friendly: str | None = None
            output_queue: queue.Queue[str | None] = queue.Queue()

            def _reader():
                try:
                    assert proc.stdout is not None
                    for raw_line in proc.stdout:
                        self._record_detail(f"GENERATOR RAW: {raw_line.rstrip()}")
                        output_queue.put(raw_line)
                finally:
                    output_queue.put(None)

            reader = threading.Thread(target=_reader, daemon=True)
            reader.start()

            def _flush_pending():
                nonlocal last_generator_message, last_progress_emit, pending_layer_friendly
                if pending_layer_friendly is not None:
                    last_generator_message = self._emit_generator_message(
                        pending_layer_friendly,
                        last_generator_message,
                        prefix="",
                        track_eta=True,
                    )
                    last_progress_emit = time.monotonic()
                    pending_layer_friendly = None

            def _finalize_job(idx: int) -> bool:
                state = job_states[idx]
                ok = _record_generated_json_output(
                    self,
                    state["source_image"],
                    state["final_json"],
                    state["final_before"],
                    prefix="",
                    emit_outputs=True,
                )
                completed_indices.add(idx)
                return ok

            def _drain(force: bool = False):
                nonlocal active_idx, failed_job, last_preview_sig
                nonlocal last_generator_message, last_progress_emit, pending_layer_friendly
                while True:
                    try:
                        raw_line = output_queue.get_nowait()
                    except queue.Empty:
                        break
                    if raw_line is None:
                        continue
                    stripped = raw_line.strip()
                    if stripped.startswith("BATCH_JOB_START:"):
                        _flush_pending()
                        parts = stripped.split(":", 2)
                        try:
                            idx = int(parts[1])
                        except (IndexError, ValueError):
                            idx = -1
                        if 0 <= idx < len(job_states):
                            active_idx = idx
                            last_preview_sig = None
                            last_generator_message = None
                            last_progress_emit = 0.0
                            self._reset_generation_eta()
                            src = job_states[idx]["source_image"]
                            self._log_line(f"Generating ({idx + 1}/{len(job_states)}): {src}")
                            self._emit_preview("image", src)
                        continue
                    if stripped.startswith("BATCH_JOB_DONE:"):
                        _flush_pending()
                        parts = stripped.split(":", 2)
                        try:
                            idx = int(parts[1])
                        except (IndexError, ValueError):
                            idx = -1
                        if 0 <= idx < len(job_states) and idx not in completed_indices:
                            if not _finalize_job(idx):
                                failed_job = True
                        if active_idx == idx:
                            active_idx = None
                        continue
                    if stripped.startswith("BATCH_RESULTS_JSON:"):
                        continue

                    friendly = self._friendly_generator_line(raw_line)
                    if friendly and friendly.startswith("Generated layer "):
                        pending_layer_friendly = friendly
                        now_m = time.monotonic()
                        if now_m - last_progress_emit >= 0.10:
                            last_generator_message = self._emit_generator_message(
                                pending_layer_friendly,
                                last_generator_message,
                                prefix="",
                                track_eta=True,
                            )
                            last_progress_emit = now_m
                            pending_layer_friendly = None
                    else:
                        if pending_layer_friendly is not None and friendly:
                            _flush_pending()
                        last_generator_message = self._emit_generator_message(
                            friendly,
                            last_generator_message,
                            prefix="",
                            track_eta=True,
                        )
                if force:
                    _flush_pending()

            next_preview_scan = 0.0
            try:
                while proc.poll() is None:
                    if _is_generation_stopped(self):
                        self._terminate_process(proc)
                        self._log_line(tr(self.lang, "checkpoint_manual_hint"))
                        return "stopped"
                    _drain(force=False)
                    now = time.monotonic()
                    if active_idx is not None and now >= next_preview_scan:
                        next_preview_scan = now + GENERATOR_PREVIEW_SCAN_SECONDS
                        preview_files = generated_preview_files(job_states[active_idx]["source_image"])
                        if preview_files:
                            newest = preview_files[0]
                            try:
                                st = newest.stat()
                                sig = (st.st_mtime_ns, st.st_size)
                            except OSError:
                                sig = None
                            if sig is not None and sig != last_preview_sig:
                                if self._emit_preview("image", newest, force_refresh=True):
                                    last_preview_sig = sig
                    time.sleep(GENERATOR_POLL_SLEEP_SECONDS)
                if _is_generation_stopped(self):
                    return "stopped"
                reader.join(timeout=1)
                _drain(force=True)
            finally:
                self._unregister_process(proc)
                self._unregister_generator_proc(proc)

            if proc.returncode != 0:
                self._record_detail(f"GENERATOR EXIT: {proc.returncode}")
                self._log_line(tr(self.lang, "checkpoint_manual_hint"))
                self._log_line(f"Generator exited with code {proc.returncode}.")
                return "failed"

            self._record_detail("GENERATOR EXIT: 0")
            for idx in range(len(job_states)):
                if idx not in completed_indices:
                    if not _finalize_job(idx):
                        failed_job = True
            return "failed" if failed_job else "done"
        finally:
            try:
                manifest_path.unlink(missing_ok=True)
            except OSError:
                pass

    def _run_parallel_generations(
        self,
        images: list[Path],
        setting: dict[str, Any],
        generator_env: dict[str, str],
        jobs: int,
        subject_focus: dict[str, Any] | None = None,
    ) -> str:
        pending: queue.Queue[Path] = queue.Queue()
        for image_path in images:
            pending.put(image_path)
        outcomes: list[str] = []
        outcomes_lock = threading.Lock()

        def _job_runner():
            while not _is_generation_stopped(self):
                try:
                    image_path = pending.get_nowait()
                except queue.Empty:
                    return
                try:
                    run_kwargs = {"subject_focus": subject_focus} if subject_focus is not None else {}
                    outcome = self._run_one_generation(
                        image_path,
                        setting,
                        generator_env,
                        prefix=f"[{image_path.name}] ",
                        track_eta=False,
                        **run_kwargs,
                    )
                except Exception as exc:
                    self._record_detail(f"GENERATION EXCEPTION for {image_path}: {exc!r}")
                    self._log_line(f"[{image_path.name}] Generation failed: {exc}")
                    outcome = "failed"
                with outcomes_lock:
                    outcomes.append(outcome)
                    finished = len(outcomes)
                pct = (finished / max(1, len(images))) * 100.0
                self._emit(
                    "progress",
                    {
                        "percent": pct,
                        "text": tr(self.lang, "parallel_jobs_progress").format(done=finished, total=len(images)),
                    },
                )

        runners = [threading.Thread(target=_job_runner, daemon=True) for _ in range(jobs)]
        for runner in runners:
            runner.start()
        for runner in runners:
            runner.join()
        if _is_generation_stopped(self) or "stopped" in outcomes:
            return "stopped"
        if len(outcomes) != len(images):
            self._log_line(tr(self.lang, "parallel_jobs_incomplete").format(done=len(outcomes), total=len(images)))
            return "failed"
        return "failed" if "failed" in outcomes else "done"

    def _prepare_generation_paths(self, source: Path) -> Path:
        try:
            backup, output_folder = prepare_generation_copies(source, GENERATED_IMAGE_DIR, GENERATED_OUTPUT_DIR)
        except OSError as exc:
            self._log_line(tr(self.lang, "generate_backup_failed").format(error=exc))
            return source
        if backup.resolve() != source.resolve():
            self._log_line(tr(self.lang, "generate_backup_saved").format(path=backup))
        self._log_line(tr(self.lang, "generate_output_folder").format(path=output_folder))
        return backup

    def _emit_preview(self, kind: str, path: Path, force_refresh: bool = False) -> bool:
        res = self.get_preview(kind, str(path), force_refresh=force_refresh)
        if res.get("ok"):
            self._emit("preview_updated", res)
            return True
        return False

    def _run_one_generation(
        self,
        image_path: Path,
        setting: dict[str, Any],
        generator_env: dict[str, str],
        prefix: str = "",
        track_eta: bool = True,
        subject_focus: dict[str, Any] | None = None,
    ) -> str:
        source_image = Path(image_path)
        working_image = self._prepare_generation_paths(source_image)
        input_image = preprocess_input_image(working_image, setting)
        if input_image != working_image:
            self._log_line(f"{prefix}Preprocessed image: {input_image}")

        subject_mask_path, subject_detail, bg_detail = _resolve_job_subject_focus(
            self,
            source_image,
            working_image,
            setting,
            subject_focus,
            prefix=prefix,
        )

        final_json = Path(f"{generator_output_base(source_image)}.json")
        try:
            final_stat = final_json.stat()
            final_before = (final_stat.st_mtime_ns, final_stat.st_size)
        except OSError:
            final_before = None

        preview_path = generator_preview_path(source_image)
        if preview_path.exists():
            try:
                preview_path.unlink()
            except OSError:
                pass

        self._log_line(f"{prefix}Generating: {image_path}")
        self._emit_preview("image", source_image)

        flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        cmd = build_generator_command(
            input_image,
            setting,
            output_image_path=source_image,
            engine=self.selected_engine_key,
            subject_mask_path=subject_mask_path,
            subject_detail=subject_detail,
            bg_detail=bg_detail,
        )
        self._record_detail(f"GENERATOR COMMAND: {subprocess.list2cmdline([str(x) for x in cmd])}")
        self._log_line(f"{prefix}Running GPU generator with {setting['path'].name}")
        if _is_generation_stopped(self):
            return "stopped"

        DATA_ROOT.mkdir(parents=True, exist_ok=True)
        proc = self._popen_registered(
            cmd,
            cwd=DATA_ROOT,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            bufsize=1,
            text=True,
            encoding="utf-8",
            errors="replace",
            creationflags=flags,
            env=generator_env,
        )
        if proc is None:
            return "stopped"
        self._register_generator_proc(proc)

        last_preview_sig: tuple[int, int] | None = None
        last_generator_message = None
        last_progress_emit = 0.0
        pending_layer_friendly: str | None = None
        output_queue: queue.Queue[str | None] = queue.Queue()

        def _reader():
            try:
                assert proc.stdout is not None
                for raw_line in proc.stdout:
                    self._record_detail(f"GENERATOR RAW: {raw_line.rstrip()}")
                    output_queue.put(raw_line)
            finally:
                output_queue.put(None)

        reader = threading.Thread(target=_reader, daemon=True)
        reader.start()

        def _drain(force: bool = False):
            nonlocal last_generator_message, last_progress_emit, pending_layer_friendly
            while True:
                try:
                    raw_line = output_queue.get_nowait()
                except queue.Empty:
                    break
                if raw_line is None:
                    continue
                friendly = self._friendly_generator_line(raw_line)
                if friendly and friendly.startswith("Generated layer ") and track_eta:
                    pending_layer_friendly = friendly
                    now_m = time.monotonic()
                    if now_m - last_progress_emit >= 0.10:
                        last_generator_message = self._emit_generator_message(
                            pending_layer_friendly, last_generator_message, prefix=prefix, track_eta=track_eta
                        )
                        last_progress_emit = now_m
                        pending_layer_friendly = None
                else:
                    if pending_layer_friendly is not None and friendly:
                        last_generator_message = self._emit_generator_message(
                            pending_layer_friendly, last_generator_message, prefix=prefix, track_eta=track_eta
                        )
                        last_progress_emit = time.monotonic()
                        pending_layer_friendly = None
                    last_generator_message = self._emit_generator_message(
                        friendly, last_generator_message, prefix=prefix, track_eta=track_eta
                    )
            if force and pending_layer_friendly is not None:
                last_generator_message = self._emit_generator_message(
                    pending_layer_friendly, last_generator_message, prefix=prefix, track_eta=track_eta
                )
                last_progress_emit = time.monotonic()
                pending_layer_friendly = None

        next_preview_scan = 0.0
        try:
            while proc.poll() is None:
                if _is_generation_stopped(self):
                    self._terminate_process(proc)
                    self._log_line(tr(self.lang, "checkpoint_manual_hint"))
                    return "stopped"
                _drain(force=False)
                now = time.monotonic()
                if now >= next_preview_scan:
                    next_preview_scan = now + GENERATOR_PREVIEW_SCAN_SECONDS
                    preview_files = generated_preview_files(source_image)
                    if preview_files:
                        newest = preview_files[0]
                        try:
                            st = newest.stat()
                            sig = (st.st_mtime_ns, st.st_size)
                        except OSError:
                            sig = None
                        if sig is not None and sig != last_preview_sig:
                            if self._emit_preview("image", newest, force_refresh=True):
                                last_preview_sig = sig
                time.sleep(GENERATOR_POLL_SLEEP_SECONDS)
            if _is_generation_stopped(self):
                return "stopped"
            reader.join(timeout=1)
            _drain(force=True)
        finally:
            self._unregister_process(proc)
            self._unregister_generator_proc(proc)

        if proc.returncode != 0:
            self._record_detail(f"GENERATOR EXIT: {proc.returncode}")
            self._log_line(tr(self.lang, "checkpoint_manual_hint"))
            self._log_line(f"{prefix}Generator exited with code {proc.returncode}.")
            return "failed"

        self._record_detail("GENERATOR EXIT: 0")
        if not _record_generated_json_output(
            self, source_image, final_json, final_before, prefix=prefix, emit_outputs=False
        ):
            return "failed"
        return "done"

    # ------------------------------------------------------------------
    # Import & Auto-Locate
    # ------------------------------------------------------------------
    def _parse_pid_value(self, raw: str) -> int | None:
        match = re.search(r"pid\s+(\d+)", str(raw or ""), re.I)
        if match:
            return int(match.group(1))
        try:
            return int(str(raw or "").strip())
        except ValueError:
            return None

    def _pid_matches_game(self, pid: int | None, game: str) -> bool:
        profile = PROFILES.get(game)
        if not pid or not profile:
            return False
        try:
            process_name = psutil.Process(pid).name().lower()
        except psutil.Error:
            return False
        return process_name in [name.lower() for name in profile.process_names]

    def _ensure_live_game_pid(self, game: str, pid_text: str) -> int | None:
        pid = self._parse_pid_value(pid_text)
        if self._pid_matches_game(pid, game):
            return pid
        if pid:
            self._log_line(f"Selected game process pid {pid} is no longer running; refreshing process list.")
        self.refresh_processes()
        pid = self._parse_pid_value(self.selected_pid_label)
        if self._pid_matches_game(pid, game):
            return pid
        self._log_line("No live supported game process is selected. Start FH6, then click Refresh.")
        return None

    def _run_helper_subprocess(self, cmd: list[Any], timeout: int | None = None) -> int:
        self._record_detail(f"HELPER COMMAND: {subprocess.list2cmdline([str(x) for x in cmd])}")
        flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        env = os.environ.copy()
        env.update({"FORZA_PAINTER_NO_ELEVATE": "1", "FORZA_PAINTER_NO_PAUSE": "1"})
        if self.shutdown_event.is_set():
            return 130
        DATA_ROOT.mkdir(parents=True, exist_ok=True)
        proc = self._popen_registered(
            [str(x) for x in cmd],
            cwd=DATA_ROOT,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            creationflags=flags,
            env=env,
        )
        if proc is None:
            return 130
        started = time.monotonic()
        out_queue: queue.Queue[str | None] = queue.Queue()

        def _reader():
            try:
                assert proc.stdout is not None
                for raw_line in proc.stdout:
                    out_queue.put(raw_line)
            finally:
                out_queue.put(None)

        reader = threading.Thread(target=_reader, daemon=True)
        reader.start()

        def _handle_line(raw_line: str) -> None:
            self._record_detail(f"HELPER RAW: {raw_line.rstrip()}")
            cleaned = raw_line.strip()
            if cleaned and not any(
                p in cleaned.lower()
                for p in ("base:", "candidate score=", "layout candidate", "table[", "ptr=0x", "count=0x")
            ):
                self._log_line(cleaned)

        eof_seen = False
        try:
            while True:
                if self.shutdown_event.is_set():
                    self._terminate_process(proc)
                    return 130
                if timeout and (time.monotonic() - started) > timeout:
                    self._terminate_process(proc)
                    self._log_line(f"Timed out after {timeout} seconds.")
                    return 124
                try:
                    item = out_queue.get(timeout=0.05)
                except queue.Empty:
                    if proc.poll() is not None and eof_seen:
                        break
                    continue
                if item is None:
                    eof_seen = True
                    if proc.poll() is not None:
                        break
                    continue
                _handle_line(item)

            reader.join(timeout=1)
            while True:
                try:
                    item = out_queue.get_nowait()
                except queue.Empty:
                    break
                if item is not None:
                    _handle_line(item)
            return proc.returncode
        finally:
            self._unregister_process(proc)

    def _acquire_game_io(self) -> bool:
        lock = getattr(self, "_game_io_lock", None)
        if lock is None:
            lock = threading.Lock()
            self._game_io_lock = lock
        with lock:
            if getattr(self, "_game_io_running", False):
                return False
            self._game_io_running = True
            return True

    def _release_game_io(self) -> None:
        lock = getattr(self, "_game_io_lock", None)
        if lock is None:
            self._game_io_running = False
            return
        with lock:
            self._game_io_running = False

    def start_auto_locate(self, payload: dict[str, Any]) -> dict[str, Any]:
        game = str(payload.get("game") or self.selected_game or "fh6")
        pid_text = str(payload.get("pid_text") or self.selected_pid_label)
        layer_count = str(payload.get("layer_count") or "").strip()
        pid = self._ensure_live_game_pid(game, pid_text)
        if not pid or not layer_count:
            self._log_line("PID and template layer count are required.")
            return {"ok": False, "error": "PID and template layer count are required."}
        if not self._acquire_game_io():
            msg = "Another game memory operation is already running."
            self._log_line(msg)
            return {"ok": False, "error": msg}
        self.selected_game = game
        self.layer_count = layer_count
        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})

        def _worker():
            ok = False
            session = None
            try:
                ok = self._auto_locate_worker(game, pid, layer_count)
                session = _app_helpers().load_session_location() if ok else None
            except Exception as exc:
                self._log_line(f"Auto-locate failed: {exc}")
                ok = False
            finally:
                self._release_game_io()
            self._emit(
                "auto_locate_done",
                {
                    "ok": ok,
                    "count_address": f"0x{int(session['count_address']):x}" if session and "count_address" in session else "",
                    "table_address": f"0x{int(session['table_address']):x}" if session and "table_address" in session else "",
                },
            )
            self._emit("status", {"state": "done" if ok else "failed", "label": tr(self.lang, "done" if ok else "failed")})

        threading.Thread(target=_worker, daemon=True).start()
        return {"ok": True}

    def _auto_locate_worker(self, game: str, pid: int, layer_count: str) -> bool:
        app_mod = _app_helpers()
        app_mod.clear_session_location()
        cmd = [
            *app_mod.helper_command("fh6_probe"),
            "--game",
            game,
            "--pid",
            str(pid),
            "--layer-count",
            str(layer_count),
            "--auto-locate",
            "--write-session",
            SESSION_PATH,
            "--limit-mb",
            str(MEMORY_SNAPSHOT_LIMIT_MB),
            "--max-matches",
            "500000",
            "--inspect-radius",
            "0x800",
            "--max-seconds",
            str(FH6_AUTO_LOCATE_MAX_SECONDS),
        ]
        self._log_line(tr(self.lang, "locating_wait"))
        code = self._run_helper_subprocess(cmd, timeout=FH6_AUTO_LOCATE_TIMEOUT_SECONDS)
        if code == 0 and SESSION_PATH.exists():
            session = app_mod.load_session_location()
            if app_mod.session_matches_current_import(session, game, pid, layer_count):
                self._log_line(tr(self.lang, "located"))
                return True
        return False

    def start_import(self, payload: dict[str, Any]) -> dict[str, Any]:
        with self.outputs_lock:
            json_snapshot = list(self.json_files)
        if not json_snapshot:
            self._log_line("No JSON files selected.")
            return {"ok": False, "error": "No JSON files selected."}
        layer_count = str(payload.get("layer_count") or "").strip()
        if not layer_count:
            msg = tr(self.lang, "layer_count_required")
            self._log_line(msg)
            return {"ok": False, "error": msg, "missing_layer_count": True}

        game = str(payload.get("game") or self.selected_game or "fh6")
        pid_text = str(payload.get("pid_text") or self.selected_pid_label)
        selected_json = str(payload.get("selected_json") or "")
        paths = [Path(selected_json)] if selected_json and Path(selected_json) in json_snapshot else json_snapshot
        count_address = str(payload.get("count_address") or "")
        table_address = str(payload.get("table_address") or "")

        pid = self._ensure_live_game_pid(game, pid_text)
        if not pid:
            return {"ok": False, "error": tr(self.lang, "no_game")}
        if not self._acquire_game_io():
            msg = "Another game memory operation is already running."
            self._log_line(msg)
            return {"ok": False, "error": msg}

        self.selected_game = game
        self.layer_count = layer_count
        self.count_address = count_address
        self.table_address = table_address
        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})

        def _run_import_guarded():
            failed_exc: Exception | None = None
            try:
                self._import_worker(game, pid, layer_count, paths, count_address, table_address)
            except Exception as exc:
                failed_exc = exc
                self._log_line(f"Import failed: {exc}")
            finally:
                self._release_game_io()
            if failed_exc is not None:
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})

        threading.Thread(
            target=_run_import_guarded,
            daemon=True,
        ).start()
        return {"ok": True}

    def _import_worker(
        self,
        game: str,
        pid: int,
        layer_count: str,
        paths: list[Path],
        raw_count_address: str,
        raw_table_address: str,
    ) -> None:
        app_mod = _app_helpers()
        count_address = app_mod.parse_hex_or_empty(raw_count_address)
        table_address = app_mod.parse_hex_or_empty(raw_table_address)

        typecode_paths = [p for p in paths if app_mod.is_typecode_json(p)]
        if typecode_paths:
            if game != "fh6" or len(paths) != 1:
                self._log_line(tr(self.lang, "full_shape_single_json_required"))
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
                return
            try:
                template_count = int(layer_count)
                shape_count = app_mod.typecode_shape_count(typecode_paths[0])
            except Exception as exc:
                self._log_line(f"{tr(self.lang, 'full_shape_invalid_json')}: {exc}")
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
                return
            if shape_count > template_count:
                self._log_line(f"{tr(self.lang, 'full_shape_too_many_shapes')} JSON={shape_count}, template={template_count}")
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
                return
            self._full_shape_import_worker(pid, template_count, shape_count, typecode_paths[0])
            return

        if not count_address and not table_address and game == "fh6":
            app_mod.clear_session_location()
            self._log_line(tr(self.lang, "locating"))
            located = self._auto_locate_worker(game, pid, layer_count)
            session = app_mod.load_session_location()
            if located and app_mod.session_matches_current_import(session, game, pid, layer_count):
                count_address = f"0x{int(session['count_address']):x}"
                table_address = f"0x{int(session['table_address']):x}"
            else:
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
                return

        for path in paths:
            cmd = [*app_mod.helper_command("main"), "--game", game, "--no-preview", "--pid", str(pid)]
            if count_address:
                cmd.extend(["--layer-count-address", count_address])
            if table_address:
                cmd.extend(["--layer-table-address", table_address])
            if game == "fh6" and layer_count:
                cmd.extend(["--layer-count-value", str(layer_count)])
            cmd.append(path)
            code = self._run_helper_subprocess(cmd)
            if code != 0:
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
                return
        self._emit("status", {"state": "done", "label": tr(self.lang, "done")})

    def _full_shape_import_worker(self, pid: int, template_count: int, shape_count: int, json_path: Path) -> None:
        app_mod = _app_helpers()
        run_dir = self._full_shape_run_dir("import", json_path.stem)
        self.full_shape_last_run_dir = run_dir
        backup_path = run_dir / "import-backup.json"
        import_report = run_dir / "import-report.json"

        try:
            self._log_line(f"{tr(self.lang, 'full_shape_importing')} shapes={shape_count}, template={template_count}")
            _group, table, _probe_report = self._locate_full_shape_group(
                pid, template_count, run_dir, "import-template"
            )

            import_cmd = [
                *app_mod.helper_command("fh6_typecode_import"),
                "--pid",
                str(pid),
                "--table",
                str(table),
                "--json",
                json_path,
                "--template-count",
                str(template_count),
                "--compact-supported-layers",
                "--allow-unknown-low-byte",
                "--backup",
                backup_path,
                "--report",
                import_report,
                "--write",
                "--clear-unused",
            ]
            if self._run_helper_subprocess(import_cmd, timeout=360) != 0:
                raise RuntimeError("import helper exited with an error")
            report = json.loads(import_report.read_text(encoding="utf-8"))
            imported = int(report.get("imported_layer_count") or 0)
            if imported <= 0 or int(report.get("failure_count") or 0) > 0:
                raise RuntimeError(f"Full-shape import failed: imported={imported}")
            self._log_line(tr(self.lang, "full_shape_import_done").format(count=imported))
            if app_mod.is_text_vinyl_typecode_json(json_path):
                self._log_line(tr(self.lang, "text_import_reload_reminder"))
            self._emit("status", {"state": "done", "label": tr(self.lang, "done")})
        except Exception as exc:
            self._log_line(f"{tr(self.lang, 'full_shape_failed')}: {exc}")
            self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})

    # ------------------------------------------------------------------
    # Log Export
    # ------------------------------------------------------------------
    def export_detailed_log(self) -> dict[str, Any]:
        initial = f"forza-painter-fh6-log-{datetime.now().strftime('%Y%m%d-%H%M%S')}.txt"
        USER_OUTPUT_ROOT.mkdir(parents=True, exist_ok=True)
        output = self._file_dialog_save(
            str(USER_OUTPUT_ROOT),
            initial,
            ("Text log (*.txt)", "All files (*.*)"),
        )
        if not output:
            return {"ok": False}
        with self.detailed_log_lock:
            detail_log = "\n".join(self.detailed_log_lines).strip()
        header = "\n".join(
            [
                f"{APP_DISPLAY_NAME} detailed log",
                f"Generated at: {datetime.now().isoformat(timespec='seconds')}",
                f"App version: {__version__}",
                f"Platform: {platform.platform()}",
                f"Root: {ROOT}",
                f"Data root: {DATA_ROOT}",
                f"Engine: {self.selected_engine_key}",
                "",
            ]
        )
        body = f"{header}=== Detailed Event Log ===\n{detail_log or '<empty>'}\n"
        if len(body) > DETAILED_LOG_OUTPUT_LIMIT:
            body = body[-DETAILED_LOG_OUTPUT_LIMIT:]
        try:
            Path(output).write_text(body, encoding="utf-8")
        except OSError as exc:
            self._log_line(f"Failed to export detailed log: {exc}")
            return {"ok": False, "error": str(exc)}
        self._log_line(f"Detailed log exported: {output}")
        return {"ok": True, "path": output}
