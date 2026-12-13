"""Adaptive DPI-aware window geometry calculation for pywebview."""

from __future__ import annotations

from dataclasses import dataclass
import os
from typing import Any, Mapping, Sequence


DEFAULT_WINDOW_WIDTH = 1380
DEFAULT_WINDOW_HEIGHT = 860
DEFAULT_WORK_AREA_RATIO = 0.88


@dataclass(frozen=True)
class WorkArea:
    """Usable screen working area in logical (DIP) coordinates."""

    x: int
    y: int
    width: int
    height: int
    scale: float = 1.0

    def contains_point(self, px: float, py: float) -> bool:
        return (
            self.x <= px < (self.x + self.width)
            and self.y <= py < (self.y + self.height)
        )


@dataclass(frozen=True)
class WindowGeometry:
    """Resolved window dimensions, position, and minimum bounds in logical pixels."""

    width: int
    height: int
    x: int | None
    y: int | None
    min_width: int
    min_height: int
    maximized: bool = False


def _adaptive_min_size(work_w: int, work_h: int) -> tuple[int, int]:
    min_w = min(820, max(640, int(work_w * 0.65)))
    min_h = min(560, max(480, int(work_h * 0.70)))
    return min(min_w, max(1, work_w)), min(min_h, max(1, work_h))


def _clamp(value: int, low: int, high: int) -> int:
    if high < low:
        return low
    return max(low, min(high, value))


def _parse_int(value: Any) -> int | None:
    if isinstance(value, bool) or value is None:
        return None
    try:
        return int(round(float(value)))
    except (TypeError, ValueError):
        return None


def compute_window_geometry(
    work_areas: Sequence[WorkArea],
    saved_geometry: Mapping[str, Any] | None = None,
) -> WindowGeometry:
    """Compute safe initial window bounds from connected working areas and saved state."""
    areas = [a for a in work_areas if a.width > 0 and a.height > 0]
    if not areas:
        areas = [WorkArea(0, 0, DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT, 1.0)]

    primary = areas[0]

    saved_w = _parse_int((saved_geometry or {}).get("window_width"))
    saved_h = _parse_int((saved_geometry or {}).get("window_height"))
    saved_x = _parse_int((saved_geometry or {}).get("window_x"))
    saved_y = _parse_int((saved_geometry or {}).get("window_y"))
    saved_max = bool((saved_geometry or {}).get("window_maximized", False))

    if saved_w is not None and saved_h is not None and saved_w > 0 and saved_h > 0:
        target_area = primary
        on_connected_screen = False
        if saved_x is not None and saved_y is not None:
            center_x = saved_x + saved_w / 2.0
            center_y = saved_y + saved_h / 2.0
            for area in areas:
                if area.contains_point(center_x, center_y):
                    target_area = area
                    on_connected_screen = True
                    break

        min_w, min_h = _adaptive_min_size(target_area.width, target_area.height)
        width = _clamp(saved_w, min_w, target_area.width)
        height = _clamp(saved_h, min_h, target_area.height)

        if on_connected_screen and saved_x is not None and saved_y is not None:
            max_x = target_area.x + max(0, target_area.width - width)
            max_y = target_area.y + max(0, target_area.height - height)
            x = _clamp(saved_x, target_area.x, max_x)
            y = _clamp(saved_y, target_area.y, max_y)
        else:
            x = target_area.x + max(0, (target_area.width - width) // 2)
            y = target_area.y + max(0, (target_area.height - height) // 2)

        return WindowGeometry(
            width=width,
            height=height,
            x=x,
            y=y,
            min_width=min_w,
            min_height=min_h,
            maximized=saved_max,
        )

    min_w, min_h = _adaptive_min_size(primary.width, primary.height)
    target_w = round(primary.width * DEFAULT_WORK_AREA_RATIO)
    target_h = round(primary.height * DEFAULT_WORK_AREA_RATIO)
    width = _clamp(target_w, min_w, min(DEFAULT_WINDOW_WIDTH, primary.width))
    height = _clamp(target_h, min_h, min(DEFAULT_WINDOW_HEIGHT, primary.height))
    x = primary.x + max(0, (primary.width - width) // 2)
    y = primary.y + max(0, (primary.height - height) // 2)

    return WindowGeometry(
        width=width,
        height=height,
        x=x,
        y=y,
        min_width=min_w,
        min_height=min_h,
        maximized=saved_max,
    )


def _extract_frame_rect(screen: Any) -> tuple[int, int, int, int] | None:
    frame = getattr(screen, "frame", None)
    if frame is not None:
        for attrs in (("X", "Y", "Width", "Height"), ("x", "y", "width", "height")):
            if all(hasattr(frame, attr) for attr in attrs):
                x, y, w, h = (int(getattr(frame, attr)) for attr in attrs)
                if w > 0 and h > 0:
                    return x, y, w, h
    if all(hasattr(screen, attr) for attr in ("x", "y", "width", "height")):
        x, y, w, h = int(screen.x), int(screen.y), int(screen.width), int(screen.height)
        if w > 0 and h > 0:
            return x, y, w, h
    return None


def _win32_primary_work_area() -> WorkArea | None:
    if os.name != "nt":
        return None
    try:
        import ctypes
        from ctypes import wintypes

        rect = wintypes.RECT()
        spi_getworkarea = 0x0030
        if not ctypes.windll.user32.SystemParametersInfoW(spi_getworkarea, 0, ctypes.byref(rect), 0):
            return None
        scale = 1.0
        try:
            dpi = ctypes.windll.user32.GetDpiForSystem()
            if dpi > 0:
                scale = float(dpi) / 96.0
        except Exception:
            scale = 1.0
        width = max(1, int(round((rect.right - rect.left) / scale)))
        height = max(1, int(round((rect.bottom - rect.top) / scale)))
        x = int(round(rect.left / scale))
        y = int(round(rect.top / scale))
        return WorkArea(x=x, y=y, width=width, height=height, scale=scale)
    except Exception:
        return None


def get_logical_work_areas(webview_module: Any = None) -> list[WorkArea]:
    """Read logical working areas from pywebview screens with Win32 fallback."""
    areas: list[WorkArea] = []
    try:
        mod = webview_module
        if mod is None:
            import webview as mod  # type: ignore[no-redef]
        screens = list(getattr(mod, "screens", []) or [])
        for screen in screens:
            rect = _extract_frame_rect(screen)
            if rect is None:
                continue
            scale = float(getattr(screen, "scale", 1.0) or 1.0)
            if scale <= 0:
                scale = 1.0
            areas.append(WorkArea(x=rect[0], y=rect[1], width=rect[2], height=rect[3], scale=scale))
    except Exception:
        areas = []

    if not areas:
        win32_area = _win32_primary_work_area()
        if win32_area is not None:
            areas.append(win32_area)

    if not areas:
        areas.append(WorkArea(0, 0, DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT, 1.0))

    return areas
