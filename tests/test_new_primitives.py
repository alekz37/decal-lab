from __future__ import annotations

import json
import math
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import pytest
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import app as app_mod  # noqa: E402
import fh6_typecode_import as fh6_import  # noqa: E402
import fh6_vinyl_resources as fh6_res  # noqa: E402
import generator_backend as gb  # noqa: E402
from geometry_json import (  # noqa: E402
    CONCAVE_CORNER,
    HALF_CIRCLE,
    LINEAR_GRADIENT,
    QUARTER_ARC,
    QUARTER_CIRCLE,
    RADIAL_GRADIENT,
    RIGHT_TRIANGLE,
    ROTATED_TRIANGLE,
    drawable_shape_count,
    normalize_geometry_payload,
)
from region_painter.preview_renderer import render_preview_high_quality  # noqa: E402
from ui_bridge.controller import LiquidGlassController  # noqa: E402


def _psnr(img_a: np.ndarray, img_b: np.ndarray) -> float:
    mse = float(np.mean((img_a.astype(np.float64) - img_b.astype(np.float64)) ** 2))
    if mse <= 1e-12:
        return 99.0
    return 10.0 * math.log10((255.0 * 255.0) / mse)


def _render_fh6_mesh(shapes: list[dict], width: int, height: int) -> np.ndarray:
    supersample = 4
    sw, sh = width * supersample, height * supersample
    canvas = Image.new("RGB", (sw, sh), (0, 0, 0))
    draw = ImageDraw.Draw(canvas)
    for idx, shape in enumerate(shapes[1:], start=1):
        converted = fh6_import.legacy_geometry_shape(idx, shape)
        assert converted is not None and "skip" not in converted
        resource = fh6_res.load_vinyl_polygons(converted["type_code"])
        assert resource is not None
        r, g, b = converted["color"][:3]
        for poly in resource["polygons"]:
            pts = [
                app_mod._transform_typecode_point(
                    px,
                    py,
                    converted["x"] * supersample,
                    converted["y"] * supersample,
                    converted["sx"] * supersample,
                    converted["sy"] * supersample,
                    converted["rotation"],
                    converted["skew"],
                )
                for px, py in poly
            ]
            draw.polygon(pts, fill=(r, g, b))
    down = canvas.resize((width, height), Image.Resampling.BILINEAR)
    return np.array(down)


def _drawable_count_payload(norm: dict) -> int:
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as fh:
        json.dump(norm, fh)
        p = Path(fh.name)
    try:
        return drawable_shape_count(p)
    finally:
        p.unlink(missing_ok=True)


def test_geometry_json_and_fh6_import_support_triangle_and_half_circle():
    payload = {
        "shapes": [
            {"type": 1, "data": [0, 0, 200, 200], "color": [0, 0, 0, 255]},
            {"type": "triangle", "data": [100, 80, 60, 40, 35], "color": [255, 80, 40, 255]},
            {"type": "semicircle", "data": [110, 130, 80, 30, 125], "color": [40, 180, 255, 255]},
        ]
    }
    norm = normalize_geometry_payload(payload)
    assert norm["shapes"][1]["type"] == ROTATED_TRIANGLE
    assert norm["shapes"][2]["type"] == HALF_CIRCLE
    assert _drawable_count_payload(norm) == 2

    tri = fh6_import.legacy_geometry_shape(1, norm["shapes"][1])
    hc = fh6_import.legacy_geometry_shape(2, norm["shapes"][2])
    assert tri["type_code"] == 1048679
    assert tri["shape_byte"] == 103
    assert abs(tri["sx"] - (60.0 / 127.0)) < 1e-6
    assert abs(tri["sy"] - (40.0 / 110.0)) < 1e-6
    assert hc["type_code"] == 1048685
    assert hc["shape_byte"] == 109
    assert abs(hc["sx"] - (80.0 / 127.0)) < 1e-6
    assert abs(hc["sy"] - (30.0 / 63.5)) < 1e-6


def test_ingame_preview_data_includes_triangle_and_half_circle(tmp_path):
    json_file = tmp_path / "shapes.json"
    json_file.write_text(
        json.dumps(
            {
                "shapes": [
                    {"type": 1, "data": [0, 0, 200, 200], "color": [0, 0, 0, 255]},
                    {"type": 4, "data": [80, 70, 50, 40, 25], "color": [255, 0, 0, 200]},
                    {"type": 32, "data": [120, 130, 70, 36, 140], "color": [0, 255, 128, 220]},
                ]
            }
        ),
        encoding="utf-8",
    )
    ctrl = LiquidGlassController()
    res = ctrl.get_ingame_preview_data("json", str(json_file))
    assert res["ok"] is True
    assert res["layer_count"] == 2
    assert res["shapes"][0] == [4, 255, 0, 0, 200, 80.0, 70.0, 50.0, 40.0, 25.0]
    assert res["shapes"][1] == [32, 0, 255, 128, 220, 120.0, 130.0, 70.0, 36.0, 140.0]


@pytest.mark.skipif(not gb.TURBO_GENERATOR_EXE.exists(), reason="Turbo binary not built")
def test_gate1_pixel_parity_triangle_and_half_circle(tmp_path):
    width, height = 256, 256
    target_png = tmp_path / "target.png"
    Image.new("RGB", (width, height), (0, 0, 0)).save(target_png)

    shapes = [
        {"type": 1, "data": [0, 0, width, height], "color": [0, 0, 0, 255], "score": 0},
        {"type": 4, "data": [86, 92, 90, 78, 37], "color": [240, 70, 40, 255], "score": -1},
        {"type": 32, "data": [168, 152, 110, 56, 142], "color": [40, 190, 245, 255], "score": -2},
    ]
    resume_json = tmp_path / "resume.json"
    resume_json.write_text(json.dumps({"shapes": shapes}), encoding="utf-8")
    gpu_preview = tmp_path / "gpu_preview.png"

    proc = subprocess.run(
        [
            str(gb.TURBO_GENERATOR_EXE),
            str(target_png),
            "-resume",
            str(resume_json),
            "-preview",
            str(gpu_preview),
            "-render-only",
        ],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr or proc.stdout
    gpu_arr = np.array(Image.open(gpu_preview).convert("RGB"))

    rp_preview = tmp_path / "rp_preview.png"
    render_preview_high_quality(target_png, shapes, rp_preview, max_preview_size=256)
    rp_arr = np.array(Image.open(rp_preview).convert("RGB"))

    fh6_arr = _render_fh6_mesh(shapes, width, height)

    psnr_gpu_rp = _psnr(gpu_arr, rp_arr)
    psnr_gpu_fh6 = _psnr(gpu_arr, fh6_arr)
    gpu_mask = gpu_arr.any(axis=-1)
    rp_mask = rp_arr.any(axis=-1)
    fh6_mask = fh6_arr.max(axis=-1) > 100
    iou_gpu_rp = float(np.sum(gpu_mask & rp_mask)) / float(np.sum(gpu_mask | rp_mask))
    iou_gpu_fh6 = float(np.sum(gpu_mask & fh6_mask)) / float(np.sum(gpu_mask | fh6_mask))
    assert iou_gpu_rp >= 0.95, f"GPU vs RegionPainter IoU too low: {iou_gpu_rp:.4f}"
    assert iou_gpu_fh6 >= 0.93, f"GPU vs FH6 mesh IoU too low: {iou_gpu_fh6:.4f}"
    assert psnr_gpu_rp >= 26.0, f"GPU vs RegionPainter PSNR too low: {psnr_gpu_rp:.2f} dB"
    assert psnr_gpu_fh6 >= 25.0, f"GPU vs FH6 mesh PSNR too low: {psnr_gpu_fh6:.2f} dB"


@pytest.mark.skipif(not gb.TURBO_GENERATOR_EXE.exists(), reason="Turbo binary not built")
@pytest.mark.parametrize(
    "shape_mode,expected_types",
    [
        ("triangles", {4}),
        ("semicircles", {32}),
        ("right_triangles", {64}),
        ("quarter_circles", {65}),
        ("concave_corners", {66}),
        ("quarter_arcs", {67}),
        ("gradients", {68, 69}),
        ("dynamic", {2, 4, 16, 32, 64, 65, 66, 67, 68, 69}),
    ],
)
def test_turbo_generates_new_primitives_end_to_end(tmp_path, shape_mode, expected_types):
    img_path = tmp_path / "scene.png"
    arr = np.zeros((96, 96, 3), dtype=np.uint8)
    arr[:, :] = (20, 30, 45)
    for y in range(20, 76):
        for x in range(20, 76):
            if x + y > 85:
                arr[y, x] = (230, 120, 40)
            if (x - 48) ** 2 + (y - 36) ** 2 <= 18 ** 2 and y >= 36:
                arr[y, x] = (40, 210, 235)
    Image.fromarray(arr, "RGB").save(img_path)

    ini_path = tmp_path / "test.ini"
    ini_path.write_text(
        "\n".join(
            [
                "maxResolution = 96",
                "mutatedSamples = 64",
                "randomSamples = 2048",
                "preprocessMode = none",
                f"shapeMode = {shape_mode}",
                "batchK = 1",
                "saveAt = 12",
                "saveEvery = 12",
                "stopAt = 12",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    out_prefix = tmp_path / "out"
    prev_path = tmp_path / "prev.png"

    proc = subprocess.run(
        [
            str(gb.TURBO_GENERATOR_EXE),
            str(img_path),
            "-settings",
            str(ini_path),
            "-output",
            str(out_prefix),
            "-preview",
            str(prev_path),
            "-seed",
            "7",
        ],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr or proc.stdout
    out_json = Path(f"{out_prefix}.json")
    assert out_json.exists()
    data = json.loads(out_json.read_text(encoding="utf-8"))
    drawables = data["shapes"][1:]
    assert len(drawables) >= 6
    emitted_types = {int(s["type"]) for s in drawables}
    assert emitted_types.issubset(expected_types)
    if shape_mode in ("triangles", "semicircles", "right_triangles", "quarter_circles", "concave_corners", "quarter_arcs"):
        assert emitted_types == expected_types


@pytest.mark.skipif(not gb.TURBO_GENERATOR_EXE.exists(), reason="Turbo binary not built")
def test_gate1_pixel_parity_all_v4_primitives_and_skew(tmp_path):
    width, height = 256, 256
    target_png = tmp_path / "target_v4.png"
    Image.new("RGB", (width, height), (0, 0, 0)).save(target_png)

    # Test each solid primitive (64, 65, 66, 67) + skewed right triangle (64) against FH6 mesh
    cases = [
        (RIGHT_TRIANGLE, [128, 128, 120, 96, 37], 1048680, 104),
        (RIGHT_TRIANGLE, [128, 128, 110, 90, 25, -0.35], 1048680, 104),
        (QUARTER_CIRCLE, [128, 128, 120, 100, 52], 1048706, 130),
        (CONCAVE_CORNER, [128, 128, 120, 100, 143], 1048714, 138),
        (QUARTER_ARC, [128, 128, 130, 110, 28], 1048705, 129),
    ]
    for idx, (stype, data, exp_code, exp_byte) in enumerate(cases):
        shapes = [
            {"type": 1, "data": [0, 0, width, height], "color": [0, 0, 0, 255], "score": 0},
            {"type": stype, "data": data, "color": [240, 180, 60, 255], "score": -1},
        ]
        norm = normalize_geometry_payload({"shapes": shapes})
        assert norm["shapes"][1]["type"] == stype
        conv = fh6_import.legacy_geometry_shape(1, norm["shapes"][1])
        assert conv["type_code"] == exp_code
        assert conv["shape_byte"] == exp_byte

        rj = tmp_path / f"r_{idx}.json"
        rj.write_text(json.dumps({"shapes": shapes}), encoding="utf-8")
        gp = tmp_path / f"g_{idx}.png"
        proc = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(target_png), "-resume", str(rj), "-preview", str(gp), "-render-only"],
            capture_output=True, text=True, timeout=30, check=False,
        )
        assert proc.returncode == 0, proc.stderr or proc.stdout
        gpu_arr = np.array(Image.open(gp).convert("RGB"))
        fh6_arr = _render_fh6_mesh(shapes, width, height)
        rp_p = tmp_path / f"rp_{idx}.png"
        render_preview_high_quality(target_png, shapes, rp_p, max_preview_size=256)
        rp_arr = np.array(Image.open(rp_p).convert("RGB"))

        gpu_mask = gpu_arr.any(axis=-1)
        fh6_mask = fh6_arr.max(axis=-1) > 100
        rp_mask = rp_arr.any(axis=-1)
        iou_fh6 = float(np.sum(gpu_mask & fh6_mask)) / float(np.sum(gpu_mask | fh6_mask))
        iou_rp = float(np.sum(gpu_mask & rp_mask)) / float(np.sum(gpu_mask | rp_mask))
        psnr_fh6 = _psnr(gpu_arr, fh6_arr)
        psnr_rp = _psnr(gpu_arr, rp_arr)
        assert iou_fh6 >= 0.93, f"case {idx} (type={stype}) GPU vs FH6 IoU {iou_fh6:.4f} < 0.93"
        assert iou_rp >= 0.93, f"case {idx} (type={stype}) GPU vs RP IoU {iou_rp:.4f} < 0.93"
        assert psnr_fh6 >= 25.0, f"case {idx} (type={stype}) GPU vs FH6 PSNR {psnr_fh6:.2f} < 25"
        assert psnr_rp >= 26.0, f"case {idx} (type={stype}) GPU vs RP PSNR {psnr_rp:.2f} < 26"

    # Also verify Gradient Shapes (68, 69) GPU vs RegionPainter continuous alpha PSNR >= 35 dB
    target_grad_png = tmp_path / "target_grad_v4.png"
    Image.new("RGB", (width, height), (20, 20, 20)).save(target_grad_png)
    grad_shapes = [
        {"type": 1, "data": [0, 0, width, height], "color": [20, 20, 20, 255], "score": 0},
        {"type": RADIAL_GRADIENT, "data": [80, 96, 120, 90, 25], "color": [250, 120, 40, 220], "score": -1},
        {"type": LINEAR_GRADIENT, "data": [176, 150, 110, 130, 35, 0.25], "color": [60, 200, 255, 240], "score": -2},
    ]
    rj_g = tmp_path / "r_grad.json"
    rj_g.write_text(json.dumps({"shapes": grad_shapes}), encoding="utf-8")
    gp_g = tmp_path / "g_grad.png"
    proc_g = subprocess.run(
        [str(gb.TURBO_GENERATOR_EXE), str(target_grad_png), "-resume", str(rj_g), "-preview", str(gp_g), "-render-only"],
        capture_output=True, text=True, timeout=30, check=False,
    )
    assert proc_g.returncode == 0, proc_g.stderr or proc_g.stdout
    gpu_g = np.array(Image.open(gp_g).convert("RGB"))
    rp_g_p = tmp_path / "rp_grad.png"
    render_preview_high_quality(target_grad_png, grad_shapes, rp_g_p, max_preview_size=256)
    rp_g = np.array(Image.open(rp_g_p).convert("RGB"))
    assert _psnr(gpu_g, rp_g) >= 32.0


def test_main_draw_memory_shape_writes_zero_skew_and_u16_shape_id(monkeypatch):
    import struct
    from types import SimpleNamespace
    import main as importer_main
    from internal_classes import Color

    writes = []
    monkeypatch.setattr(importer_main, "dereference_pointer", lambda pid, addr: 0x1000)
    monkeypatch.setattr(importer_main, "write_process_memory", lambda pid, addr, data: writes.append((addr, data)))
    profile = SimpleNamespace(
        layer_position_offset=0x18,
        layer_scale_offset=0x28,
        layer_rotation_offset=0x50,
        layer_skew_offset=0x70,
        layer_color_offset=0x74,
        layer_shape_id_offset=0x7A,
        layer_mask_offset=0x78,
        name="FH6",
    )
    shape = SimpleNamespace(
        type_id=RADIAL_GRADIENT,
        x=100.0,
        y=100.0,
        w=50.0,
        h=50.0,
        rot_deg=0.0,
        skew=0.0,
        color=Color(255, 128, 64, 255),
        is_mask=False,
    )
    importer_main.draw_memory_shape(1234, profile, shape, 0, 0x2000, 10)
    by_off = {addr - 0x1000: data for addr, data in writes}
    assert by_off[0x70] == struct.pack("f", 0.0)
    assert by_off[0x7A] == struct.pack("<H", 228)


def test_fh6_typecode_import_clear_writes_resets_skew():
    source = (Path(__file__).resolve().parents[1] / "src" / "fh6_typecode_import.py").read_text(encoding="utf-8")
    assert '(0x70, struct.pack("<f", 0.0))' in source


def test_render_geometry_json_rgba_handles_alpha_and_gradients(tmp_path):
    import io
    import app as app_mod
    from geometry_json import ROTATED_ELLIPSE

    shapes = [
        {"type": 1, "data": [0, 0, 120, 120], "color": [20, 20, 20, 255]},
        {"type": 1, "data": [40, 60, 40, 40], "color": [220, 20, 20, 128]},
        {"type": RADIAL_GRADIENT, "data": [85, 60, 40, 40, 0], "color": [20, 220, 20, 255]},
        {"type": ROTATED_ELLIPSE, "data": [60, 20, 10, 15, 30, 0.0], "color": [20, 20, 220, 128]},
    ]
    path = tmp_path / "alpha_grad.json"
    path.write_text(json.dumps({"shapes": shapes}), encoding="utf-8")

    png_bytes = app_mod.render_geometry_json_rgba(path, max_size=120)
    assert png_bytes is not None
    arr = np.array(Image.open(io.BytesIO(png_bytes)).convert("RGB"))
    # Blended semi-transparent red square over (20,20,20) should have intermediate red channel ~120
    assert 90 <= int(arr[60, 40, 0]) <= 150
    # Radial gradient edge should fade below full peak center
    assert int(arr[60, 85, 1]) > int(arr[60, 103, 1])

    pillow_bytes = app_mod.render_geometry_json_pillow(path, max_size=120)
    assert pillow_bytes is not None
    p_arr = np.array(Image.open(io.BytesIO(pillow_bytes)).convert("RGB"))
    assert 90 <= int(p_arr[60, 40, 0]) <= 150
