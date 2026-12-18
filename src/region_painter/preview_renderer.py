"""Preview renderer — same approach as scripts/heatmap.py render_preview.

Uses cv2 ellipse/rectangle draw calls with numpy boolean-mask alpha blending.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

import numpy as np

from utils import load_cv2

_EXE_PREVIEW_GLOB = "_exe_preview.*.png"


def _copy_exe_preview(
    output_dir: str | Path,
    preview_png: str | Path,
    max_preview_size: int = 500,
) -> bool:
    import shutil
    from PIL import Image as PILImage

    output_dir = Path(output_dir)
    preview_png = Path(preview_png)
    previews = sorted(
        output_dir.glob(_EXE_PREVIEW_GLOB),
        key=lambda p: p.stat().st_mtime, reverse=True,
    )
    if not previews:
        return False
    shutil.copy2(previews[0], preview_png)
    try:
        img = PILImage.open(preview_png)
        w, h = img.size
        if max(w, h) > max_preview_size:
            ratio = max_preview_size / max(w, h)
            img = img.resize((max(1, int(w * ratio)), max(1, int(h * ratio))), PILImage.LANCZOS)
            img.save(preview_png, "PNG")
    except Exception:
        pass
    return True


# ---------------------------------------------------------------------------
# Canvas rendering — identical to scripts/heatmap.py render_preview
# ---------------------------------------------------------------------------

def _draw_shapes_to_canvas(cv2, np, shapes, image_w, image_h):
    """Draw shapes onto a BGR canvas, matching heatmap.py."""
    canvas = np.zeros((image_h, image_w, 3), dtype=np.uint8)

    bg = shapes[0]
    bg_color = bg.get("color", [0, 0, 0, 0])
    if len(bg_color) == 4 and int(bg_color[3]) > 0:
        bg_r, bg_g, bg_b, _bg_a = [int(c) for c in bg_color]
        cv2.rectangle(canvas, (0, 0), (image_w, image_h), (bg_b, bg_g, bg_r), thickness=-1)
    # else: keep black (transparent)

    yy, xx = np.mgrid[0:image_h, 0:image_w].astype(np.float32)
    fx_full = xx + 0.5
    fy_full = yy + 0.5
    for shape in shapes[1:]:
        color = shape.get("color", [])
        if len(color) == 4 and int(color[3]) <= 0:
            continue
        r, g, b, a = [int(c) for c in color]
        shape_type = int(shape["type"])
        data = shape["data"]

        bbox = shape_pixel_bbox(shape_type, data, image_w, image_h, pad=2)
        if bbox is None:
            continue
        x0, y0, x1, y1 = bbox
        fx_sub = fx_full[y0:y1, x0:x1]
        fy_sub = fy_full[y0:y1, x0:x1]
        alpha_mult = _make_shape_alpha_f32(shape_type, data, fx_sub, fy_sub)
        if alpha_mult is None:
            continue
        where = alpha_mult > 0.0
        if not np.any(where):
            continue
        canvas_sub = canvas[y0:y1, x0:x1]
        eff_a = (a / 255.0) * alpha_mult[where]
        if a >= 255 and np.all(alpha_mult[where] >= 0.999):
            canvas_sub[where] = (b, g, r)
        else:
            canvas_sub[where] = (
                (1.0 - eff_a[:, None]) * canvas_sub[where].astype(np.float32)
                + eff_a[:, None] * np.array([b, g, r], dtype=np.float32)
            ).astype(np.uint8)

    return canvas


# ---------------------------------------------------------------------------
# Public API
# ---------------------------------------------------------------------------

def render_shapes_to_array(shapes: list[dict], target_path: str | Path) -> "np.ndarray | None":
    """Render *shapes* on top of the target image (for composite)."""
    target_path = Path(target_path)
    if not shapes:
        return None
    bg_data = shapes[0].get("data", [])
    if len(bg_data) < 4:
        return None
    image_w = int(bg_data[2])
    image_h = int(bg_data[3])

    loaded = load_cv2()
    if not loaded:
        return None
    cv2, np = loaded
    # Load target as base canvas.
    canvas = cv2.imread(str(target_path), cv2.IMREAD_COLOR)
    if canvas is None:
        return None
    if canvas.shape[1] != image_w or canvas.shape[0] != image_h:
        canvas = cv2.resize(canvas, (image_w, image_h), interpolation=cv2.INTER_AREA)
    # Draw shapes on top (skip shapes[0] — target is the background).
    yy, xx = np.mgrid[0:image_h, 0:image_w].astype(np.float32)
    fx_full = xx + 0.5
    fy_full = yy + 0.5
    for shape in shapes[1:]:
        color = shape.get("color", [])
        if len(color) == 4 and int(color[3]) <= 0:
            continue
        r, g, b, a = [int(c) for c in color]
        shape_type = int(shape["type"])
        data = shape["data"]

        bbox = shape_pixel_bbox(shape_type, data, image_w, image_h, pad=2)
        if bbox is None:
            continue
        x0, y0, x1, y1 = bbox
        fx_sub = fx_full[y0:y1, x0:x1]
        fy_sub = fy_full[y0:y1, x0:x1]
        alpha_mult = _make_shape_alpha_f32(shape_type, data, fx_sub, fy_sub)
        if alpha_mult is None:
            continue
        where = alpha_mult > 0.0
        if not np.any(where):
            continue
        canvas_sub = canvas[y0:y1, x0:x1]
        eff_a = (a / 255.0) * alpha_mult[where]
        if a >= 255 and np.all(alpha_mult[where] >= 0.999):
            canvas_sub[where] = (b, g, r)
        else:
            canvas_sub[where] = (
                (1.0 - eff_a[:, None]) * canvas_sub[where].astype(np.float32)
                + eff_a[:, None] * np.array([b, g, r], dtype=np.float32)
            ).astype(np.uint8)
    return canvas


def render_preview(
    target_path: str | Path,
    shapes: list[dict],
    output_path: str | Path,
    max_preview_size: int = 500,
) -> None:
    """Render *shapes* exactly like heatmap.py and save as BGR PNG."""
    target_path = Path(target_path)
    output_path = Path(output_path)

    loaded = load_cv2()
    if not loaded:
        _copy_exe_preview(output_path.parent, output_path, max_preview_size)
        return

    cv2, np = loaded
    if not shapes:
        return
    bg_data = shapes[0].get("data", [])
    if len(bg_data) < 4:
        return
    image_w = int(bg_data[2])
    image_h = int(bg_data[3])

    canvas = _draw_shapes_to_canvas(cv2, np, shapes, image_w, image_h)

    if max(image_w, image_h) > max_preview_size:
        ratio = max_preview_size / max(image_w, image_h)
        new_w = max(1, int(image_w * ratio))
        new_h = max(1, int(image_h * ratio))
        canvas = cv2.resize(canvas, (new_w, new_h), interpolation=cv2.INTER_LANCZOS4)

    # Build RGBA: R,G,B from canvas (BGR→RGB), alpha=255 where non-black.
    alpha = np.where(canvas.max(axis=2) > 0, 255, 0).astype(np.uint8)
    rgba = np.dstack([canvas[:, :, 2], canvas[:, :, 1], canvas[:, :, 0], alpha])

    output_path.parent.mkdir(parents=True, exist_ok=True)
    from PIL import Image as PILImage
    PILImage.fromarray(rgba, "RGBA").save(str(output_path), "PNG")


# ---------------------------------------------------------------------------
# High-quality renderer — matches Go generator's float32 RGBA approach
# ---------------------------------------------------------------------------

def render_preview_high_quality(
    target_path: str | Path,
    shapes: list[dict],
    output_path: str | Path,
    max_preview_size: int = 500,
) -> None:
    """Render shapes with sub-pixel float32 RGBA blending (matches Go generator).

    Optimizations:
    - Renders directly at preview resolution (no full-res then downscale).
    - Pre-computes coordinate grids once (fx, fy) and reuses across all shapes.
    """
    target_path = Path(target_path)
    output_path = Path(output_path)

    if not shapes:
        return
    bg_data = shapes[0].get("data", [])
    if len(bg_data) < 4:
        return
    image_w = int(bg_data[2])
    image_h = int(bg_data[3])

    # --- Determine canvas size: render directly at preview resolution ---
    max_dim = max(image_w, image_h)
    if max_dim > max_preview_size:
        scale = max_preview_size / max_dim
    else:
        scale = 1.0
    pw = max(1, int(image_w * scale))
    ph = max(1, int(image_h * scale))

    # Load target image as float32 RGBA canvas (0-1), already at preview size.
    try:
        from PIL import Image as PILImage
        target_img = PILImage.open(target_path).convert("RGBA")
        if target_img.size != (pw, ph):
            target_img = target_img.resize((pw, ph), PILImage.LANCZOS)
        canvas = np.array(target_img, dtype=np.float32) / 255.0
    except Exception:
        # Fallback: start with transparent canvas.
        canvas = np.zeros((ph, pw, 4), dtype=np.float32)
        bg_color = shapes[0].get("color", [0, 0, 0, 0])
        if len(bg_color) == 4 and int(bg_color[3]) > 0:
            canvas[:, :, 0] = int(bg_color[0]) / 255.0
            canvas[:, :, 1] = int(bg_color[1]) / 255.0
            canvas[:, :, 2] = int(bg_color[2]) / 255.0
            canvas[:, :, 3] = int(bg_color[3]) / 255.0

    # --- Pre-compute coordinate grids once for all shapes (plan 2) ---
    yy, xx = np.mgrid[:ph, :pw]
    fx = xx.astype(np.float32) + 0.5
    fy = yy.astype(np.float32) + 0.5

    # --- Draw each shape with sub-pixel float32 alpha blending ---
    for shape in shapes[1:]:
        color = shape.get("color", [])
        if len(color) < 4 or int(color[3]) <= 0:
            continue
        r = int(color[0]) / 255.0
        g = int(color[1]) / 255.0
        b = int(color[2]) / 255.0
        a = int(color[3]) / 255.0
        shape_type = int(shape["type"])
        data = shape["data"]

        # Scale shape coordinates to preview size.
        scaled_data = _scale_shape_data(shape_type, data, scale)

        bbox = shape_pixel_bbox(shape_type, scaled_data, pw, ph, pad=2)
        if bbox is None:
            continue
        x0, y0, x1, y1 = bbox
        fx_sub = fx[y0:y1, x0:x1]
        fy_sub = fy[y0:y1, x0:x1]
        alpha_mult = _make_shape_alpha_f32(shape_type, scaled_data, fx_sub, fy_sub)
        if alpha_mult is None:
            continue

        # Alpha blend: dst = dst*(1-eff_a) + src*eff_a  (all 4 channels)
        nz = alpha_mult > 0.0
        if not np.any(nz):
            continue
        canvas_sub = canvas[y0:y1, x0:x1]
        eff_a = a * alpha_mult[nz]
        inv_a = 1.0 - eff_a
        canvas_sub[nz, 0] = canvas_sub[nz, 0] * inv_a + r * eff_a
        canvas_sub[nz, 1] = canvas_sub[nz, 1] * inv_a + g * eff_a
        canvas_sub[nz, 2] = canvas_sub[nz, 2] * inv_a + b * eff_a
        canvas_sub[nz, 3] = canvas_sub[nz, 3] * inv_a + eff_a

    # Convert back to uint8 RGBA and save (no resize needed — already at preview size).
    result = (np.clip(canvas * 255.0, 0, 255)).astype(np.uint8)
    from PIL import Image as PILImage
    pil_img = PILImage.fromarray(result, "RGBA")

    output_path.parent.mkdir(parents=True, exist_ok=True)
    pil_img.save(str(output_path), "PNG")


def _scale_shape_data(shape_type: int, data: list, scale: float) -> list:
    """Scale shape coordinates by *scale* (x, y, w, h are scaled; rot_deg and optional skew unchanged)."""
    if shape_type == 1:  # Rectangle: [x, y, w, h]
        return [data[0] * scale, data[1] * scale, data[2] * scale, data[3] * scale]
    elif shape_type in (2, 4, 16, 32, 64, 65, 66, 67, 68, 69):
        out = [data[0] * scale, data[1] * scale, data[2] * scale, data[3] * scale, data[4]]
        if len(data) >= 6:
            out.append(data[5])
        return out
    return data


def _make_shape_alpha_f32(shape_type: int, data: list, fx: "np.ndarray", fy: "np.ndarray"):
    """Generate a float32 alpha multiplier mask [0..1] for a shape with sub-pixel precision."""
    if shape_type == 1:  # Rectangle
        x, y, sw, sh = [float(v) for v in data[:4]]
        return ((fx >= x - sw / 2.0) & (fx <= x + sw / 2.0) & (fy >= y - sh / 2.0) & (fy <= y + sh / 2.0)).astype(np.float32)
    elif shape_type == 16:  # Rotated Ellipse
        x, y, sw, sh = [float(v) for v in data[:4]]
        rot_deg = float(data[4]) if len(data) >= 5 else 0.0
        theta = np.radians(-90.0 + rot_deg)
        cos_t, sin_t = np.cos(theta), np.sin(theta)
        rx = max(1e-3, abs(sh))
        ry = max(1e-3, abs(sw))
        dx = fx - x
        dy = fy - y
        xr = dx * cos_t + dy * sin_t
        yr = -dx * sin_t + dy * cos_t
        return ((xr * xr) / (rx * rx) + (yr * yr) / (ry * ry) <= 1.0).astype(np.float32)
    elif shape_type in (2, 4, 32, 64, 65, 66, 67, 68, 69):
        x, y, sw, sh = [float(v) for v in data[:4]]
        rot_deg = float(data[4]) if len(data) >= 5 else 0.0
        skew = float(data[5]) if (len(data) >= 6 and shape_type != 68) else 0.0
        theta = np.radians(rot_deg)
        cos_t, sin_t = np.cos(theta), np.sin(theta)
        dx = fx - x
        dy = fy - y
        lx = dx * cos_t + dy * sin_t
        ly = -dx * sin_t + dy * cos_t
        hw = max(1.0, sw * 0.5)
        hh = max(1.0, sh * 0.5)
        u = (lx - skew * ly) / hw
        v = ly / hh
        in_box = (u >= -1.0 - 1e-4) & (u <= 1.0 + 1e-4) & (v >= -1.0 - 1e-4) & (v <= 1.0 + 1e-4)
        if shape_type == 2:
            return in_box.astype(np.float32)
        if shape_type == 4:
            return (in_box & (np.abs(u) <= 0.5 * (v + 1.0) + 1e-4)).astype(np.float32)
        if shape_type == 32:
            t = 0.5 * (v + 1.0)
            return (in_box & (u * u + t * t <= 1.0 + 1e-4)).astype(np.float32)
        if shape_type == 64:
            return (in_box & (v >= u - 1e-4)).astype(np.float32)
        if shape_type == 65:
            return (in_box & ((u + 1.0) ** 2 + (v + 1.0) ** 2 <= 4.0 + 1e-4)).astype(np.float32)
        if shape_type == 66:
            return (in_box & ((u - 1.0) ** 2 + (v + 1.0) ** 2 >= 4.0 - 1e-4)).astype(np.float32)
        if shape_type == 67:
            r2 = (u + 1.0) ** 2 + (v + 1.0) ** 2
            return (in_box & (r2 <= 4.0 + 1e-4) & (r2 >= 1.6889 - 1e-4)).astype(np.float32)
        if shape_type == 68:
            r = np.sqrt(u * u + v * v)
            return np.clip(1.0 - r, 0.0, 1.0).astype(np.float32)
        if shape_type == 69:
            return np.where(in_box, np.clip(0.5 * (1.0 - v), 0.0, 1.0), 0.0).astype(np.float32)
    return None


def shape_pixel_bbox(
    shape_type: int,
    data: list,
    width: int,
    height: int,
    pad: int = 2,
) -> tuple[int, int, int, int] | None:
    """Return clamped inclusive-exclusive pixel bounds ``(x0, y0, x1, y1)`` for a shape."""
    if width <= 0 or height <= 0:
        return None
    if shape_type == 1:
        if len(data) < 4:
            return None
        cx, cy, sw, sh = [float(v) for v in data[:4]]
        hx = abs(sw) * 0.5
        hy = abs(sh) * 0.5
    elif shape_type == 16:
        if len(data) < 4:
            return None
        cx, cy, sw, sh = [float(v) for v in data[:4]]
        rot_deg = float(data[4]) if len(data) >= 5 else 0.0
        theta = math.radians(-90.0 + rot_deg)
        cos_t = math.cos(theta)
        sin_t = math.sin(theta)
        rx = max(1e-3, abs(sh))
        ry = max(1e-3, abs(sw))
        hx = math.hypot(rx * cos_t, ry * sin_t)
        hy = math.hypot(rx * sin_t, ry * cos_t)
    elif shape_type in (2, 4, 32, 64, 65, 66, 67, 68, 69):
        if len(data) < 4:
            return None
        cx, cy, sw, sh = [float(v) for v in data[:4]]
        rot_deg = float(data[4]) if len(data) >= 5 else 0.0
        skew = float(data[5]) if (len(data) >= 6 and shape_type != 68) else 0.0
        hw = max(1.0, abs(sw) * 0.5)
        hh = max(1.0, abs(sh) * 0.5)
        theta = math.radians(rot_deg)
        cos_t = math.cos(theta)
        sin_t = math.sin(theta)
        hx = max(
            abs((sx_s * hw + skew * sy_s * hh) * cos_t - (sy_s * hh) * sin_t)
            for sx_s in (-1.0, 1.0)
            for sy_s in (-1.0, 1.0)
        )
        hy = max(
            abs((sx_s * hw + skew * sy_s * hh) * sin_t + (sy_s * hh) * cos_t)
            for sx_s in (-1.0, 1.0)
            for sy_s in (-1.0, 1.0)
        )
    else:
        return None
    x0 = max(0, int(math.floor(cx - hx - pad)))
    x1 = min(width, int(math.ceil(cx + hx + pad)))
    y0 = max(0, int(math.floor(cy - hy - pad)))
    y1 = min(height, int(math.ceil(cy + hy + pad)))
    if x0 >= x1 or y0 >= y1:
        return None
    return x0, y0, x1, y1


def _make_shape_mask_f32(shape_type: int, data: list, fx: "np.ndarray", fy: "np.ndarray"):
    """Generate a boolean mask for a shape with sub-pixel precision.

    *fx* and *fy* are pre-computed coordinate grids (float32) covering the
    canvas, already offset by +0.5 for sub-pixel accuracy.  They should be
    computed once and reused across all shapes.
    """
    alpha_mult = _make_shape_alpha_f32(shape_type, data, fx, fy)
    if alpha_mult is None:
        return None
    return alpha_mult > 0.0


def prune_shapes_for_region(
    shapes: list[dict],
    mask: "Image.Image",
    width: int,
    height: int,
) -> tuple[list[dict], int]:
    """Prune shapes based on a selection mask for region-focused painting.

    Shapes that have *any* pixel inside the mask are kept.
    Shapes completely outside the mask are deleted (they are irrelevant
    to the current region pass).  No occlusion culling is performed.

    Returns ``(pruned_shapes, num_kept_type16)``.
    """
    import math
    from PIL import Image as PILImage

    import numpy as np  # local import to avoid top-level dependency

    # Convert PIL mask to numpy uint8 array (1 = inside selection).
    mask_np = np.array(mask.resize((width, height), PILImage.NEAREST), dtype=np.uint8)
    mask_bin = (mask_np > 0).astype(np.uint8)

    keep = [False] * len(shapes)
    keep[0] = True  # background shape always kept

    for j in range(1, len(shapes)):
        s = shapes[j]
        stype = s.get("type", 0)
        if stype not in (2, 4, 16, 32, 64, 65, 66, 67, 68, 69):
            keep[j] = True
            continue

        data = s.get("data", [])
        if len(data) < 5:
            keep[j] = True
            continue

        cx, cy, sw, sh, rot_deg = data[:5]
        skew = float(data[5]) if (len(data) >= 6 and stype != 68) else 0.0
        has_pixels_in_mask = False

        if stype in (2, 4, 32, 64, 65, 66, 67, 68, 69):
            hw = max(1.0, float(sw) * 0.5)
            hh = max(1.0, float(sh) * 0.5)
            theta = math.radians(rot_deg)
            cos_t = math.cos(theta)
            sin_t = math.sin(theta)
            hx = max(abs((sx_s * hw + skew * sy_s * hh) * cos_t - (sy_s * hh) * sin_t) for sx_s in (-1.0, 1.0) for sy_s in (-1.0, 1.0)) + 1.0
            hy = max(abs((sx_s * hw + skew * sy_s * hh) * sin_t + (sy_s * hh) * cos_t) for sx_s in (-1.0, 1.0) for sy_s in (-1.0, 1.0)) + 1.0
            x0 = max(0, int(cx - hx))
            x1 = min(width, int(cx + hx) + 1)
            y0 = max(0, int(cy - hy))
            y1 = min(height, int(cy + hy) + 1)
            if x0 < x1 and y0 < y1:
                sub_mask = mask_bin[y0:y1, x0:x1]
                ys, xs = np.nonzero(sub_mask)
                if ys.size > 0:
                    dx = (x0 + xs).astype(np.float64) + 0.5 - cx
                    dy = (y0 + ys).astype(np.float64) + 0.5 - cy
                    lx = dx * cos_t + dy * sin_t
                    ly = -dx * sin_t + dy * cos_t
                    u = (lx - skew * ly) / hw
                    v = ly / hh
                    in_b = (u >= -1.0) & (u <= 1.0) & (v >= -1.0) & (v <= 1.0)
                    if stype == 2 or stype == 69:
                        hit = in_b
                    elif stype == 4:
                        hit = in_b & (np.abs(u) <= 0.5 * (v + 1.0))
                    elif stype == 32:
                        t = 0.5 * (v + 1.0)
                        hit = in_b & (u * u + t * t <= 1.0)
                    elif stype == 64:
                        hit = in_b & (v >= u)
                    elif stype == 65:
                        hit = in_b & ((u + 1.0) ** 2 + (v + 1.0) ** 2 <= 4.0)
                    elif stype == 66:
                        hit = in_b & ((u - 1.0) ** 2 + (v + 1.0) ** 2 >= 4.0)
                    elif stype == 67:
                        r2 = (u + 1.0) ** 2 + (v + 1.0) ** 2
                        hit = in_b & (r2 >= 1.6889) & (r2 <= 4.0)
                    else:
                        hit = (u * u + v * v) < 1.0
                    has_pixels_in_mask = bool(np.any(hit))
        else:
            rx = max(1.0, float(sw))
            ry = max(1.0, float(sh))

            theta = math.radians(rot_deg)
            cos_t = math.cos(theta)
            sin_t = math.sin(theta)
            inv_rx2 = 1.0 / (rx * rx)
            inv_ry2 = 1.0 / (ry * ry)

            hx = math.hypot(rx * cos_t, ry * sin_t)
            hy = math.hypot(rx * sin_t, ry * cos_t)
            x0 = max(0, int(math.floor(cx - hx)) - 1)
            x1 = min(width, int(math.ceil(cx + hx)) + 2)
            y0 = max(0, int(math.floor(cy - hy)) - 1)
            y1 = min(height, int(math.ceil(cy + hy)) + 2)
            if x0 < x1 and y0 < y1:
                sub_mask = mask_bin[y0:y1, x0:x1]
                ys, xs = np.nonzero(sub_mask)
                if ys.size > 0:
                    dx = (x0 + xs).astype(np.float64) + 0.5 - cx
                    dy = (y0 + ys).astype(np.float64) + 0.5 - cy
                    xr = dx * cos_t + dy * sin_t
                    yr = -dx * sin_t + dy * cos_t
                    has_pixels_in_mask = bool(np.any(xr * xr * inv_rx2 + yr * yr * inv_ry2 <= 1.0))

        # Keep shapes that intersect the mask; delete those completely outside.
        keep[j] = has_pixels_in_mask

    pruned = [s for i, s in enumerate(shapes) if keep[i]]
    num_drawables = sum(
        1 for s in pruned[1:]
        if s.get("type", 0) in (1, 2, 4, 16, 32, 64, 65, 66, 67, 68, 69)
    )
    return pruned, num_drawables


def load_shapes_from_json(json_path: str | Path) -> list[dict]:
    """Load the ``shapes`` list from a geometry JSON file."""
    with open(json_path, "r", encoding="utf-8") as fh:
        payload = json.load(fh)
    if isinstance(payload, list):
        return payload
    return payload.get("shapes", [])
