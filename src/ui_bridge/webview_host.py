"""Edge WebView2 host for the Liquid Glass UI."""

from __future__ import annotations

import ctypes
import os
from pathlib import Path
from typing import Any

from app_paths import DATA_ROOT, RESOURCE_ROOT, SOURCE_DIR
from ui_bridge.controller import LiquidGlassController
from version import app_title


WEBUI_DIR = SOURCE_DIR / "webui"
WEBUI_PROFILE_DIR = DATA_ROOT / "runtime" / "webview2-profile"
_WIN32_ICON_HANDLES: list[int] = []


def _apply_win32_window_icon(hwnd: int) -> None:
    """Apply the custom application ICO to the native Win32 titlebar and taskbar."""
    icon_path = RESOURCE_ROOT / "assets" / "icon.ico"
    if not icon_path.is_file():
        return
    try:
        user32 = ctypes.windll.user32
        load_image = user32.LoadImageW
        load_image.argtypes = [
            ctypes.c_void_p,
            ctypes.c_wchar_p,
            ctypes.c_uint,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_uint,
        ]
        load_image.restype = ctypes.c_void_p

        send_message = user32.SendMessageW
        send_message.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_void_p, ctypes.c_void_p]
        send_message.restype = ctypes.c_void_p

        image_icon = 1
        lr_loadfromfile = 0x0010
        wm_seticon = 0x0080
        icon_small = 0
        icon_big = 1

        small_hicon = load_image(None, str(icon_path), image_icon, 16, 16, lr_loadfromfile)
        big_hicon = load_image(None, str(icon_path), image_icon, 32, 32, lr_loadfromfile)
        if small_hicon:
            _WIN32_ICON_HANDLES.append(int(small_hicon))
            send_message(hwnd, wm_seticon, icon_small, small_hicon)
        if big_hicon:
            _WIN32_ICON_HANDLES.append(int(big_hicon))
            send_message(hwnd, wm_seticon, icon_big, big_hicon)
    except Exception:
        pass


def _apply_win32_dark_titlebar(window_title: str) -> None:
    """Enable Windows 11/10 immersive dark titlebar for the native WebView2 window."""
    if os.name != "nt":
        return
    try:
        user32 = ctypes.windll.user32
        dwmapi = ctypes.windll.dwmapi
        find_window = user32.FindWindowW
        find_window.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p]
        find_window.restype = ctypes.c_void_p
        hwnd = find_window(None, str(window_title))
        if not hwnd:
            return
        _apply_win32_window_icon(hwnd)
        value = ctypes.c_int(1)
        # DWMWA_USE_IMMERSIVE_DARK_MODE = 20 (Win10 20H1+ / Win11), fallback 19
        res = dwmapi.DwmSetWindowAttribute(
            ctypes.c_void_p(hwnd), 20, ctypes.byref(value), ctypes.sizeof(value)
        )
        if res != 0:
            dwmapi.DwmSetWindowAttribute(
                ctypes.c_void_p(hwnd), 19, ctypes.byref(value), ctypes.sizeof(value)
            )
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
