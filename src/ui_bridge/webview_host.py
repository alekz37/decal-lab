"""Edge WebView2 host for the Liquid Glass UI."""

from __future__ import annotations

import ctypes
import os
from pathlib import Path
from typing import Any

from app_paths import DATA_ROOT, SOURCE_DIR
from ui_bridge.controller import LiquidGlassController
from version import app_title


WEBUI_DIR = SOURCE_DIR / "webui"
WEBUI_PROFILE_DIR = DATA_ROOT / "runtime" / "webview2-profile"


def _apply_win32_dark_titlebar(window_title: str) -> None:
    """Enable Windows 11/10 immersive dark titlebar for the native WebView2 window."""
    if os.name != "nt":
        return
    try:
        user32 = ctypes.windll.user32
        dwmapi = ctypes.windll.dwmapi
        hwnd = user32.FindWindowW(None, str(window_title))
        if not hwnd:
            return
        value = ctypes.c_int(1)
        # DWMWA_USE_IMMERSIVE_DARK_MODE = 20 (Win10 20H1+ / Win11), fallback 19
        res = dwmapi.DwmSetWindowAttribute(hwnd, 20, ctypes.byref(value), ctypes.sizeof(value))
        if res != 0:
            dwmapi.DwmSetWindowAttribute(hwnd, 19, ctypes.byref(value), ctypes.sizeof(value))
    except Exception:
        pass


def _attach_drag_drop(window: Any, controller: LiquidGlassController) -> None:
    """Bind pywebview DOM drop handler to forward real OS file paths to Python."""
    try:
        from webview.dom import DOMEventHandler

        def _on_drop(event: dict[str, Any]) -> None:
            files = (event.get("dataTransfer") or {}).get("files") or []
            paths = [str(f.get("pywebviewFullPath")) for f in files if f.get("pywebviewFullPath")]
            if not paths:
                return
            images = [p for p in paths if Path(p).suffix.lower() in (".png", ".jpg", ".jpeg", ".bmp")]
            jsons = [p for p in paths if Path(p).suffix.lower() == ".json"]
            if images:
                res = controller.add_image_paths(images)
                controller._emit("images_updated", res)
            if jsons:
                res = controller.add_json_paths(jsons)
                controller._emit("json_files_updated", res)
            if images or jsons:
                controller._emit("files_dropped", {"images": images, "jsons": jsons})

        window.dom.document.events.drop += DOMEventHandler(_on_drop, prevent_default=True, stop_propagation=True)
    except Exception:
        pass


def launch_liquid_glass_ui(initial_images: list[str] | None = None) -> None:
    """Start the Liquid Glass desktop window via pywebview (Edge WebView2)."""
    import webview

    WEBUI_PROFILE_DIR.mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("WEBVIEW2_USER_DATA_FOLDER", str(WEBUI_PROFILE_DIR))

    controller = LiquidGlassController(initial_images)
    title = app_title()
    index_url = (WEBUI_DIR / "index.html").resolve().as_uri()
    bg_color = "#000000" if getattr(controller, "ui_theme", "glass") == "oled" else "#070a11"

    window = webview.create_window(
        title=title,
        url=index_url,
        js_api=controller,
        width=1380,
        height=860,
        min_size=(1060, 680),
        background_color=bg_color,
    )
    controller.attach_window(window)

    def _on_closing() -> None:
        controller.shutdown()

    window.events.closing += _on_closing

    def _on_started() -> None:
        _apply_win32_dark_titlebar(title)
        _attach_drag_drop(window, controller)
        controller.start_background_checks()

    webview.start(
        func=_on_started,
        gui="edgechromium",
        private_mode=False,
        storage_path=str(WEBUI_PROFILE_DIR),
        debug=False,
    )
