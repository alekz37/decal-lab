"""Persist lightweight UI preferences (first-run flags, telemetry layout)."""

from __future__ import annotations

import json
import os
import threading
from pathlib import Path
from typing import Any, Dict

from app_paths import DATA_ROOT

PREFERENCES_PATH = DATA_ROOT / "runtime" / "settings" / "ui_preferences.json"

# Must match the values of the LANGUAGES mapping in app.py. Empty string
# means "never chosen" and the app falls back to English.
SUPPORTED_UI_LANGUAGES = ("en", "pt-br", "zh", "zh-tw", "ko", "es", "it")
SUPPORTED_UI_GLASS_MODES = ("full", "eco")
SUPPORTED_UI_THEMES = ("glass", "oled")


def _default_preferences() -> Dict[str, Any]:
    return {
        "first_run_complete": False,
        "telemetry_compact": True,
        "write_workspace_signature": True,
        "text_import_shape_notice_dismissed": False,
        "generator_gpu_device": "",
        "generator_engine": "turbo",
        "generator_parallel_jobs": 1,
        "subject_focus_enabled": False,
        "subject_detail_mode": "auto",
        "ui_language": "",
        "ui_glass_mode": "full",
        "ui_theme": "glass",
        "window_width": None,
        "window_height": None,
        "window_x": None,
        "window_y": None,
        "window_maximized": False,
    }


def _sanitize_opt_int(value: Any, *, positive_only: bool = False) -> int | None:
    if isinstance(value, bool) or value is None:
        return None
    try:
        parsed = int(round(float(value)))
    except (TypeError, ValueError):
        return None
    if positive_only and parsed <= 0:
        return None
    return parsed


def load_ui_preferences() -> Dict[str, Any]:
    prefs = _default_preferences()
    try:
        if PREFERENCES_PATH.is_file():
            payload = json.loads(PREFERENCES_PATH.read_text(encoding="utf-8"))
            if isinstance(payload, dict):
                prefs.update(payload)
    except (OSError, json.JSONDecodeError):
        pass
    prefs["first_run_complete"] = bool(prefs.get("first_run_complete"))
    prefs["telemetry_compact"] = bool(prefs.get("telemetry_compact", True))
    prefs["write_workspace_signature"] = bool(prefs.get("write_workspace_signature", True))
    prefs["text_import_shape_notice_dismissed"] = bool(prefs.get("text_import_shape_notice_dismissed"))
    prefs["generator_gpu_device"] = str(prefs.get("generator_gpu_device") or "")
    engine = str(prefs.get("generator_engine") or "turbo").strip().lower()
    prefs["generator_engine"] = engine if engine in ("turbo", "legacy") else "turbo"
    try:
        prefs["generator_parallel_jobs"] = max(1, int(prefs.get("generator_parallel_jobs") or 1))
    except (TypeError, ValueError):
        prefs["generator_parallel_jobs"] = 1
    prefs["ui_language"] = str(prefs.get("ui_language") or "")
    if prefs["ui_language"] not in SUPPORTED_UI_LANGUAGES:
        prefs["ui_language"] = ""
    glass_mode = str(prefs.get("ui_glass_mode") or "full").strip().lower()
    prefs["ui_glass_mode"] = glass_mode if glass_mode in SUPPORTED_UI_GLASS_MODES else "full"
    theme = str(prefs.get("ui_theme") or "glass").strip().lower()
    prefs["ui_theme"] = theme if theme in SUPPORTED_UI_THEMES else "glass"
    prefs["subject_focus_enabled"] = bool(prefs.get("subject_focus_enabled", False))
    sf_mode = str(prefs.get("subject_detail_mode") or "auto").strip().lower()
    prefs["subject_detail_mode"] = "manual" if sf_mode == "manual" else "auto"
    prefs["window_width"] = _sanitize_opt_int(prefs.get("window_width"), positive_only=True)
    prefs["window_height"] = _sanitize_opt_int(prefs.get("window_height"), positive_only=True)
    prefs["window_x"] = _sanitize_opt_int(prefs.get("window_x"))
    prefs["window_y"] = _sanitize_opt_int(prefs.get("window_y"))
    prefs["window_maximized"] = bool(prefs.get("window_maximized", False))
    return prefs


def save_ui_preferences(prefs: Dict[str, Any]) -> None:
    tmp_path = PREFERENCES_PATH.with_name(
        f"{PREFERENCES_PATH.stem}.{os.getpid()}.{threading.get_ident()}.tmp.json"
    )
    try:
        PREFERENCES_PATH.parent.mkdir(parents=True, exist_ok=True)
        merged = _default_preferences()
        merged.update(prefs)
        tmp_path.write_text(json.dumps(merged, indent=2) + "\n", encoding="utf-8")
        os.replace(str(tmp_path), str(PREFERENCES_PATH))
    except OSError:
        try:
            tmp_path.unlink(missing_ok=True)
        except OSError:
            pass
