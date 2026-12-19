from __future__ import annotations

import io
import json
import subprocess
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

from app import render_source_image
from app_paths import ROOT
from geometry_json import ROTATED_ELLIPSE, ROTATED_RECTANGLE


TURBO_EXE = ROOT / "bin" / "forza-painter-engine.exe"


def _make_transparent_png(path: Path) -> None:
    rgba = np.zeros((128, 128, 4), dtype=np.uint8)
    # Centered 48x48 opaque red square [40..88, 40..88]
    rgba[40:88, 40:88] = [220, 40, 40, 255]
    Image.fromarray(rgba, mode="RGBA").save(path)


def test_source_preview_preserves_png_alpha(tmp_path):
    src = tmp_path / "alpha_square.png"
    _make_transparent_png(src)

    png_bytes = render_source_image(src, (256, 256))
    assert png_bytes is not None
    with Image.open(io.BytesIO(png_bytes)) as img:
        assert img.mode == "RGBA"
        assert img.getpixel((0, 0))[3] == 0
        assert img.getpixel((64, 64))[3] == 255


def test_turbo_does_not_bleed_into_transparent_png_regions(tmp_path):
    assert TURBO_EXE.is_file(), f"Missing binary: {TURBO_EXE}"

    src = tmp_path / "alpha_square.png"
    _make_transparent_png(src)

    ini_path = tmp_path / "fast.ini"
    ini_path.write_text(
        "[Settings]\n"
        "stopAt = 20\n"
        "maxResolution = 128\n"
        "randomSamples = 2000\n"
        "mutatedSamples = 512\n"
        "saveAt = 20\n"
        "forceOpaque = false\n"
        "posterizeLevels = 0\n",
        encoding="utf-8",
    )

    out_base = tmp_path / "out"
    proc = subprocess.run(
        [
            str(TURBO_EXE),
            str(src),
            "-settings",
            str(ini_path),
            "-output",
            str(out_base),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert proc.returncode == 0, f"turbo failed: {proc.stdout}\n{proc.stderr}"

    out_json = Path(f"{out_base}.json")
    assert out_json.is_file()
    payload = json.loads(out_json.read_text(encoding="utf-8"))
    shapes = payload["shapes"]
    assert shapes[0]["color"][3] == 0

    from region_painter.preview_renderer import _make_shape_alpha_f32

    yy, xx = np.mgrid[:128, :128]
    fx = xx.astype(np.float32)
    fy = yy.astype(np.float32)
    painted_mask = np.zeros((128, 128), dtype=np.uint8)
    for sh in shapes[1:]:
        stype = int(sh.get("type", 0))
        if sh["color"][3] > 0:
            alpha_mult = _make_shape_alpha_f32(stype, sh["data"], fx, fy)
            if alpha_mult is not None:
                painted_mask[alpha_mult > 0.05] = 255

    # Allow a 4px edge margin around [40..88, 40..88] -> [36..92, 36..92]
    outside_region = np.ones((128, 128), dtype=bool)
    outside_region[36:92, 36:92] = False
    leaked = int(np.count_nonzero(painted_mask[outside_region]))
    total_outside = int(np.count_nonzero(outside_region))
    leak_ratio = leaked / max(1, total_outside)
    assert leak_ratio < 0.01, f"Transparent bleed too high: {leaked}/{total_outside} ({leak_ratio:.2%})"


def test_turbo_no_halo_bleed_on_concave_transparent_png(tmp_path):
    assert TURBO_EXE.is_file(), f"Missing binary: {TURBO_EXE}"

    # 128x128 crescent/fish-like concave silhouette with soft AA fringe
    rgba = np.zeros((128, 128, 4), dtype=np.uint8)
    mask_u8 = np.zeros((128, 128), dtype=np.uint8)
    cv2.ellipse(mask_u8, (64, 64), (44, 18), -15, 0, 360, 255, thickness=-1)
    cv2.ellipse(mask_u8, (46, 36), (12, 6), 40, 0, 360, 255, thickness=-1)
    cv2.ellipse(mask_u8, (64, 88), (18, 10), 0, 0, 360, 0, thickness=-1)
    soft_alpha = cv2.GaussianBlur(mask_u8, (5, 5), 1.0)
    rgba[..., 0] = 30
    rgba[..., 1] = 140
    rgba[..., 2] = 220
    rgba[..., 3] = soft_alpha

    src = tmp_path / "concave.png"
    Image.fromarray(rgba, mode="RGBA").save(src)

    ini_path = tmp_path / "fast.ini"
    ini_path.write_text(
        "[Settings]\n"
        "stopAt = 30\n"
        "maxResolution = 128\n"
        "randomSamples = 2000\n"
        "mutatedSamples = 512\n"
        "saveAt = 30\n"
        "forceOpaque = false\n"
        "posterizeLevels = 0\n",
        encoding="utf-8",
    )

    out_base = tmp_path / "out_concave"
    proc = subprocess.run(
        [
            str(TURBO_EXE),
            str(src),
            "-settings",
            str(ini_path),
            "-output",
            str(out_base),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert proc.returncode == 0, f"turbo failed: {proc.stdout}\n{proc.stderr}"

    payload = json.loads(Path(f"{out_base}.json").read_text(encoding="utf-8"))
    shapes = payload["shapes"]
    assert shapes[0]["color"][3] == 0

    from region_painter.preview_renderer import _make_shape_alpha_f32

    yy, xx = np.mgrid[:128, :128]
    fx = xx.astype(np.float32)
    fy = yy.astype(np.float32)
    painted_mask = np.zeros((128, 128), dtype=np.uint8)
    for sh in shapes[1:]:
        stype = int(sh.get("type", 0))
        if sh["color"][3] > 0:
            alpha_mult = _make_shape_alpha_f32(stype, sh["data"], fx, fy)
            if alpha_mult is not None:
                painted_mask[alpha_mult > 0.05] = 255

    opaque = (soft_alpha >= 128).astype(np.uint8)
    dist_out = cv2.distanceTransform(1 - opaque, cv2.DIST_L2, 5)
    far_outside = dist_out >= 3.0
    leaked = int(np.count_nonzero(painted_mask[far_outside]))
    total_far = int(np.count_nonzero(far_outside))
    leak_ratio = leaked / max(1, total_far)
    assert leak_ratio < 0.005, f"Concave halo bleed at dist>=3px too high: {leaked}/{total_far} ({leak_ratio:.2%})"


def test_turbo_upscales_small_transparent_png_without_stippling(tmp_path):
    assert TURBO_EXE.is_file(), f"Missing binary: {TURBO_EXE}"

    # 200x120 small transparent sprite with maxResolution = 1024 -> should upscale to 768x461
    rgba = np.zeros((120, 200, 4), dtype=np.uint8)
    mask_u8 = np.zeros((120, 200), dtype=np.uint8)
    cv2.ellipse(mask_u8, (100, 60), (70, 32), 0, 0, 360, 255, thickness=-1)
    rgba[..., 0] = 200
    rgba[..., 1] = 180
    rgba[..., 2] = 60
    rgba[..., 3] = mask_u8

    src = tmp_path / "small_sprite.png"
    Image.fromarray(rgba, mode="RGBA").save(src)

    ini_path = tmp_path / "upscale.ini"
    ini_path.write_text(
        "[Settings]\n"
        "stopAt = 30\n"
        "maxResolution = 1024\n"
        "randomSamples = 2000\n"
        "mutatedSamples = 512\n"
        "saveAt = 30\n"
        "forceOpaque = false\n"
        "posterizeLevels = 0\n",
        encoding="utf-8",
    )

    out_base = tmp_path / "out_small"
    proc = subprocess.run(
        [
            str(TURBO_EXE),
            str(src),
            "-settings",
            str(ini_path),
            "-output",
            str(out_base),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert proc.returncode == 0, f"turbo failed: {proc.stdout}\n{proc.stderr}"

    payload = json.loads(Path(f"{out_base}.json").read_text(encoding="utf-8"))
    shapes = payload["shapes"]
    bg_w, bg_h = shapes[0]["data"][2], shapes[0]["data"][3]
    assert (bg_w, bg_h) == (768, 461), f"Expected upscaled 768x461 canvas, got {bg_w}x{bg_h}"

    # Check no excessive 1x1 stippling and low outside bleed
    tiny_count = sum(1 for sh in shapes[1:] if max(sh["data"][2], sh["data"][3]) <= 1)
    assert tiny_count <= 3, f"Excessive 1x1 stippling on upscaled canvas: {tiny_count}/{len(shapes)-1}"

    upscaled_alpha = cv2.resize(mask_u8, (bg_w, bg_h), interpolation=cv2.INTER_CUBIC)
    opaque = (upscaled_alpha >= 128).astype(np.uint8)
    dist_out = cv2.distanceTransform(1 - opaque, cv2.DIST_L2, 5)
    far_outside = dist_out >= 4.0

    from region_painter.preview_renderer import _make_shape_alpha_f32

    yy, xx = np.mgrid[:bg_h, :bg_w]
    fx = xx.astype(np.float32)
    fy = yy.astype(np.float32)
    painted_mask = np.zeros((bg_h, bg_w), dtype=np.uint8)
    for sh in shapes[1:]:
        stype = int(sh.get("type", 0))
        if sh["color"][3] > 0:
            alpha_mult = _make_shape_alpha_f32(stype, sh["data"], fx, fy)
            if alpha_mult is not None:
                painted_mask[alpha_mult > 0.05] = 255

    leaked = int(np.count_nonzero(painted_mask[far_outside]))
    total_far = int(np.count_nonzero(far_outside))
    leak_ratio = leaked / max(1, total_far)
    assert leak_ratio < 0.005, f"Upscaled bleed at dist>=4px too high: {leaked}/{total_far} ({leak_ratio:.2%})"
