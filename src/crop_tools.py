"""Non-destructive image and Forza geometry JSON cropping helpers."""

from __future__ import annotations

import json
import math
from pathlib import Path
from typing import Any

from geometry_json import ShapeType, normalize_geometry_payload

STANDARD_FH6_TEMPLATES: tuple[int, ...] = (100, 500, 1000, 1500, 2000, 3000)
MAX_FH6_IMPORT_LAYERS = 3000
FH6_BOUNDARY_MASK_COUNT = 4


def recommend_fh6_template(total_layers: int) -> int | None:
    """Return the smallest standard FH6 template layer count >= total_layers, or None if > 3000."""
    target = max(1, int(total_layers))
    if target > MAX_FH6_IMPORT_LAYERS:
        return None
    for tmpl in STANDARD_FH6_TEMPLATES:
        if tmpl >= target:
            return tmpl
    return MAX_FH6_IMPORT_LAYERS


def _unique_crop_path(
    source_path: Path,
    crop_w: int,
    crop_h: int,
    ext: str,
    output_dir: Path | None = None,
) -> Path:
    parent = output_dir if output_dir is not None else source_path.parent
    parent.mkdir(parents=True, exist_ok=True)
    stem = source_path.stem
    base_name = f"{stem}_crop_{crop_w}x{crop_h}{ext}"
    candidate = parent / base_name
    counter = 2
    while candidate.exists():
        candidate = parent / f"{stem}_crop_{crop_w}x{crop_h}_{counter}{ext}"
        counter += 1
    return candidate


def _clamp_crop_rect(x: int | float, y: int | float, w: int | float, h: int | float, max_w: int, max_h: int) -> tuple[int, int, int, int]:
    max_w = max(1, int(max_w))
    max_h = max(1, int(max_h))
    cx = max(0, min(max_w - 1, int(round(float(x)))))
    cy = max(0, min(max_h - 1, int(round(float(y)))))
    cw = max(1, min(max_w - cx, int(round(float(w)))))
    ch = max(1, min(max_h - cy, int(round(float(h)))))
    return cx, cy, cw, ch


def _write_crop_with_fallback(
    src: Path,
    cw: int,
    ch: int,
    ext: str,
    output_path: str | Path | None,
    writer,
) -> Path:
    if output_path is not None:
        out = Path(output_path)
        out.parent.mkdir(parents=True, exist_ok=True)
        writer(out)
        return out
    primary = _unique_crop_path(src, cw, ch, ext)
    try:
        primary.parent.mkdir(parents=True, exist_ok=True)
        writer(primary)
        return primary
    except OSError:
        from app_paths import DATA_ROOT

        fallback = _unique_crop_path(src, cw, ch, ext, output_dir=DATA_ROOT / "runtime" / "crops")
        fallback.parent.mkdir(parents=True, exist_ok=True)
        writer(fallback)
        return fallback


def crop_image_file(
    source_path: str | Path,
    x: int | float,
    y: int | float,
    w: int | float,
    h: int | float,
    output_path: str | Path | None = None,
) -> dict[str, Any]:
    """Crop an image file non-destructively to a PNG file."""
    from PIL import Image, ImageOps

    src = Path(source_path)
    if not src.exists() or not src.is_file():
        raise FileNotFoundError(f"Image not found: {src}")

    with Image.open(src) as img:
        img = ImageOps.exif_transpose(img)
        orig_w, orig_h = img.size
        cx, cy, cw, ch = _clamp_crop_rect(x, y, w, h, orig_w, orig_h)
        cropped = img.crop((cx, cy, cx + cw, cy + ch))
        if cropped.mode not in ("RGB", "RGBA", "L", "LA"):
            cropped = cropped.convert("RGBA")
        out = _write_crop_with_fallback(
            src,
            cw,
            ch,
            ".png",
            output_path,
            lambda target: cropped.save(target, format="PNG"),
        )

    return {
        "ok": True,
        "source_path": str(src),
        "output_path": str(out),
        "name": out.name,
        "x": cx,
        "y": cy,
        "width": cw,
        "height": ch,
        "original_width": orig_w,
        "original_height": orig_h,
    }


def _shape_aabb(shape_type: int, data: list[Any], is_typecode: bool = False) -> tuple[float, float, float, float]:
    """Compute a conservative axis-aligned bounding box (min_x, min_y, max_x, max_y) for a shape."""
    x = float(data[0])
    y = float(data[1])
    w = abs(float(data[2]))
    h = abs(float(data[3]))
    rot_deg = float(data[4]) if len(data) >= 5 else 0.0
    skew = float(data[5]) if len(data) >= 6 else 0.0

    if not is_typecode and shape_type == int(ShapeType.ROTATED_ELLIPSE):
        # Semi-axes are (h, w) in FH6 / OpenCV ellipse convention
        rx = max(h, 0.5)
        ry = max(w, 0.5)
        theta = math.radians(-90.0 + rot_deg)
        cos_t = math.cos(theta)
        sin_t = math.sin(theta)
        half_x = math.hypot(rx * cos_t, ry * sin_t)
        half_y = math.hypot(rx * sin_t, ry * cos_t)
        return (x - half_x, y - half_y, x + half_x, y + half_y)

    if not is_typecode and shape_type == int(ShapeType.RECTANGLE):
        half_x = w * 0.5
        half_y = h * 0.5
        return (x - half_x, y - half_y, x + half_x, y + half_y)

    # Generic rotated + skewed rectangle bound around center (x, y)
    hw = w * 0.5
    hh = h * 0.5
    theta = math.radians(rot_deg)
    cos_t = math.cos(theta)
    sin_t = math.sin(theta)
    xs: list[float] = []
    ys: list[float] = []
    for lx in (-hw, hw):
        for ly in (-hh, hh):
            sx = lx + skew * ly
            sy = ly
            wx = x + sx * cos_t - sy * sin_t
            wy = y + sx * sin_t + sy * cos_t
            xs.append(wx)
            ys.append(wy)
    return (min(xs), min(ys), max(xs), max(ys))


def _intersects_crop(aabb: tuple[float, float, float, float], crop_w: int, crop_h: int, mode: str) -> bool:
    min_x, min_y, max_x, max_y = aabb
    if mode == "inside_only":
        return min_x >= 0.0 and min_y >= 0.0 and max_x <= float(crop_w) and max_y <= float(crop_h)
    # mask_edge: keep any shape that intersects [0, crop_w] x [0, crop_h]
    return max_x >= 0.0 and min_x <= float(crop_w) and max_y >= 0.0 and min_y <= float(crop_h)


def _build_live_fh6_boundary_masks(cw: int, ch: int) -> list[dict[str, Any]]:
    from text.layer_masks import MASK_ROLE_BOUNDARY, boundary_mask_center_specs

    masks: list[dict[str, Any]] = []
    for cx_px, cy_px, bw_px, bh_px in boundary_mask_center_specs(cw, ch):
        masks.append(
            {
                "type": 1048677,
                "type_word": 0x0065,
                "data": [
                    float(cx_px),
                    float(-cy_px),
                    round(float(bw_px) / 127.0, 6),
                    round(float(bh_px) / 127.0, 6),
                    0.0,
                    0.0,
                    1,
                ],
                "color": [0, 0, 0, 255],
                "mask": True,
                "mask_role": MASK_ROLE_BOUNDARY,
                "mask_enabled": True,
                "score": 0,
            }
        )
    return masks


def _live_fh6_shape_preview_aabb(app_mod: Any, shape: dict[str, Any]) -> tuple[float, float, float, float] | None:
    items = app_mod._typecode_preview_shapes_from_payload({"shapes": [shape]})
    if items:
        pts = [pt for poly in items[0]["polygons"] for pt in poly]
        if pts:
            xs = [pt[0] for pt in pts]
            ys = [pt[1] for pt in pts]
            return (min(xs), min(ys), max(xs), max(ys))
    data = list(shape.get("data") or [])
    if len(data) < 4:
        return None
    x = float(data[0])
    y = -float(data[1])
    hw = max(0.5, abs(float(data[2])) * 63.5)
    hh = max(0.5, abs(float(data[3])) * 63.5)
    return (x - hw, y - hh, x + hw, y + hh)


def _crop_typecode_payload(
    raw_payload: dict[str, Any],
    x: int | float,
    y: int | float,
    w: int | float,
    h: int | float,
    mode: str,
) -> tuple[dict[str, Any], int, int, int, int, int, int, int, int, int, int]:
    import app as app_mod
    from pixel_art_geometry import POSITION_SCALE, SIZE_SCALE, is_scaled_trace_payload
    from text.layer_masks import (
        MASK_ROLE_BOUNDARY,
        build_boundary_mask_shapes,
        partition_payload_shapes,
        shape_mask_role,
    )

    shapes = list(raw_payload.get("shapes") or [])
    drawables, existing_masks = partition_payload_shapes(shapes)

    bounds = app_mod.typecode_canvas_bounds(raw_payload)
    if bounds is not None:
        min_x, min_y, orig_w, orig_h, coord_kind = bounds
    else:
        canvas = raw_payload.get("canvas") if isinstance(raw_payload.get("canvas"), dict) else {}
        orig_w = max(1, int(raw_payload.get("width") or canvas.get("width") or 1024))
        orig_h = max(1, int(raw_payload.get("height") or canvas.get("height") or 1024))
        min_x, min_y = 0.0, 0.0
        coord_kind = "scaled_trace" if is_scaled_trace_payload(raw_payload) else "live_fh6"

    cx, cy, cw, ch = _clamp_crop_rect(x, y, w, h, orig_w, orig_h)
    crop_ox = min_x + float(cx)
    crop_oy = min_y + float(cy)
    before_layers = sum(
        1
        for s in drawables
        if not (len(s.get("color") or []) >= 4 and int((s.get("color") or [])[3]) <= 0)
    )

    def _process_shape(shape: dict[str, Any], check_mode: str) -> dict[str, Any] | None:
        color = shape.get("color") or []
        if len(color) >= 4 and int(color[3]) <= 0:
            return None
        data = list(shape.get("data") or [])
        if len(data) < 4:
            return None
        new_data = list(data)
        if coord_kind == "scaled_trace":
            px = float(data[0]) / POSITION_SCALE
            py = float(data[1]) / POSITION_SCALE
            pw = abs(float(data[2])) / SIZE_SCALE
            ph = abs(float(data[3])) / SIZE_SCALE
            rot_deg = float(data[4]) if len(data) >= 5 else 0.0
            skew = float(data[5]) if len(data) >= 6 else 0.0
            rel_x = px - crop_ox
            rel_y = py - crop_oy
            aabb = _shape_aabb(0, [rel_x, rel_y, pw, ph, rot_deg, skew], is_typecode=True)
            if not _intersects_crop(aabb, cw, ch, check_mode):
                return None
            new_data[0] = round(rel_x * POSITION_SCALE, 4)
            new_data[1] = round(rel_y * POSITION_SCALE, 4)
        else:
            world_aabb = _live_fh6_shape_preview_aabb(app_mod, shape)
            if world_aabb is None:
                return None
            rel_aabb = (
                world_aabb[0] - crop_ox,
                world_aabb[1] - crop_oy,
                world_aabb[2] - crop_ox,
                world_aabb[3] - crop_oy,
            )
            if not _intersects_crop(rel_aabb, cw, ch, check_mode):
                return None
            new_data[0] = round(float(data[0]) - crop_ox, 4)
            new_data[1] = round(float(data[1]) + crop_oy, 4)
        new_shape = dict(shape)
        new_shape["data"] = new_data
        return new_shape

    kept_drawables: list[dict[str, Any]] = []
    for shape in drawables:
        kept = _process_shape(shape, mode)
        if kept is not None:
            kept_drawables.append(kept)

    kept_non_boundary_masks: list[dict[str, Any]] = []
    for m in existing_masks:
        if shape_mask_role(m) == MASK_ROLE_BOUNDARY:
            continue
        kept_m = _process_shape(m, "mask_edge")
        if kept_m is not None:
            kept_non_boundary_masks.append(kept_m)

    boundary_masks = (
        build_boundary_mask_shapes(cw, ch)
        if coord_kind == "scaled_trace"
        else _build_live_fh6_boundary_masks(cw, ch)
    )
    out_payload = dict(raw_payload)
    out_payload["width"] = cw
    out_payload["height"] = ch
    if isinstance(out_payload.get("canvas"), dict):
        out_canvas = dict(out_payload["canvas"])
        out_canvas["width"] = cw
        out_canvas["height"] = ch
        out_payload["canvas"] = out_canvas
    out_payload["shapes"] = kept_drawables + kept_non_boundary_masks + boundary_masks
    if isinstance(out_payload.get("mask_metadata"), dict):
        meta = dict(out_payload["mask_metadata"])
        meta["drawable_count"] = len(kept_drawables)
        meta["boundary_mask_count"] = len(boundary_masks)
        meta["boundary_enabled"] = True
        out_payload["mask_metadata"] = meta

    after_layers = len(kept_drawables)
    boundary_count = len(boundary_masks)
    total_fh6_layers = after_layers + len(kept_non_boundary_masks) + boundary_count
    return out_payload, cx, cy, cw, ch, orig_w, orig_h, before_layers, after_layers, boundary_count, total_fh6_layers


def crop_geometry_json_file(
    source_path: str | Path,
    x: int | float,
    y: int | float,
    w: int | float,
    h: int | float,
    *,
    mode: str = "mask_edge",
    output_path: str | Path | None = None,
) -> dict[str, Any]:
    """Crop a Forza geometry JSON (standard or typecode) non-destructively.

    Returns exact layer counts (before, after drawable, optional background,
    +4 FH6 boundary masks, total FH6 layers, and recommended FH6 template size).
    """
    import app as app_mod

    src = Path(source_path)
    if not src.exists() or not src.is_file():
        raise FileNotFoundError(f"JSON file not found: {src}")

    crop_mode = "inside_only" if str(mode).strip().lower() == "inside_only" else "mask_edge"
    raw_payload = json.loads(src.read_text(encoding="utf-8"))
    bg_layers = 0

    if app_mod.is_typecode_payload(raw_payload):
        (
            out_payload,
            cx,
            cy,
            cw,
            ch,
            orig_w,
            orig_h,
            before_layers,
            after_layers,
            boundary_count,
            total_fh6_layers,
        ) = _crop_typecode_payload(raw_payload, x, y, w, h, crop_mode)
    else:
        normalized = normalize_geometry_payload(raw_payload)
        shapes = normalized["shapes"]
        bg = dict(shapes[0])
        orig_w = max(1, int(round(float(bg["data"][2]))))
        orig_h = max(1, int(round(float(bg["data"][3]))))
        cx, cy, cw, ch = _clamp_crop_rect(x, y, w, h, orig_w, orig_h)

        drawables = shapes[1:]
        before_layers = sum(
            1
            for s in drawables
            if not (len(s.get("color", [])) == 4 and int(s["color"][3]) <= 0)
        )

        kept_drawables: list[dict[str, Any]] = []
        for shape in drawables:
            color = shape.get("color", [])
            if len(color) == 4 and int(color[3]) <= 0:
                continue
            coords = list(shape.get("data") or [])
            if len(coords) < 4:
                continue
            shape_type = int(shape.get("type", 0))
            new_coords = list(coords)
            new_coords[0] = round(float(coords[0]) - cx)
            new_coords[1] = round(float(coords[1]) - cy)
            aabb = _shape_aabb(shape_type, new_coords, is_typecode=False)
            if not _intersects_crop(aabb, cw, ch, crop_mode):
                continue
            kept_drawables.append(
                {
                    "type": shape_type,
                    "data": new_coords,
                    "color": [int(c) for c in color],
                    "score": shape.get("score", 0),
                }
            )

        bg_color = [int(c) for c in bg.get("color", [0, 0, 0, 0])]
        bg_layers = 1 if (len(bg_color) >= 4 and bg_color[3] > 0) else 0
        bg_cropped = {
            "type": int(ShapeType.RECTANGLE),
            "data": [0, 0, cw, ch],
            "color": bg_color,
            "score": bg.get("score", 0),
        }
        out_payload = {"shapes": [bg_cropped] + kept_drawables}
        after_layers = len(kept_drawables)
        boundary_count = FH6_BOUNDARY_MASK_COUNT
        total_fh6_layers = after_layers + bg_layers + boundary_count

    payload_text = json.dumps(out_payload, separators=(",", ":"))
    out = _write_crop_with_fallback(
        src,
        cw,
        ch,
        ".json",
        output_path,
        lambda target: target.write_text(payload_text, encoding="utf-8"),
    )

    recommended_template = recommend_fh6_template(total_fh6_layers)
    return {
        "ok": True,
        "source_path": str(src),
        "output_path": str(out),
        "name": out.name,
        "mode": crop_mode,
        "x": cx,
        "y": cy,
        "width": cw,
        "height": ch,
        "original_width": orig_w,
        "original_height": orig_h,
        "before_layers": before_layers,
        "after_layers": after_layers,
        "removed_layers": max(0, before_layers - after_layers),
        "background_layers": bg_layers,
        "boundary_mask_layers": boundary_count,
        "total_fh6_layers": total_fh6_layers,
        "recommended_template": recommended_template,
        "over_fh6_limit": total_fh6_layers > MAX_FH6_IMPORT_LAYERS,
    }
