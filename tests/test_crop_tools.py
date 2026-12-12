from __future__ import annotations

import json
from pathlib import Path

from PIL import Image

from crop_tools import (
    crop_geometry_json_file,
    crop_image_file,
    recommend_fh6_template,
)
from geometry_json import ShapeType


def test_recommend_fh6_template_tiers() -> None:
    assert recommend_fh6_template(1) == 100
    assert recommend_fh6_template(100) == 100
    assert recommend_fh6_template(101) == 500
    assert recommend_fh6_template(500) == 500
    assert recommend_fh6_template(501) == 1000
    assert recommend_fh6_template(1499) == 1500
    assert recommend_fh6_template(2000) == 2000
    assert recommend_fh6_template(2996) == 3000
    assert recommend_fh6_template(3000) == 3000
    assert recommend_fh6_template(3001) is None


def test_crop_image_file_non_destructive_and_clamped(tmp_path: Path) -> None:
    src = tmp_path / "sample.png"
    img = Image.new("RGBA", (200, 100), (10, 20, 30, 255))
    for px in range(50, 120):
        for py in range(20, 70):
            img.putpixel((px, py), (255, 0, 0, 128))
    img.save(src)

    res = crop_image_file(src, 50, 20, 999, 50)
    assert res["ok"] is True
    out = Path(res["output_path"])
    assert out.exists()
    assert out != src
    assert res["width"] == 150  # clamped to 200 - 50
    assert res["height"] == 50
    with Image.open(out) as cropped:
        assert cropped.size == (150, 50)
        assert cropped.mode == "RGBA"
        assert cropped.getpixel((0, 0)) == (255, 0, 0, 128)


def test_crop_large_image_matches_preview_original_dimensions(tmp_path: Path) -> None:
    from PIL import ImageDraw
    from ui_bridge.controller import LiquidGlassController

    src = tmp_path / "large_photo.png"
    img = Image.new("RGBA", (2600, 1300), (10, 10, 10, 255))
    draw = ImageDraw.Draw(img)
    draw.rectangle((1950, 650, 2599, 1299), fill=(255, 40, 80, 255))
    img.save(src)

    ctrl = object.__new__(LiquidGlassController)
    encoded = ctrl._encode_highres_image_rgba(src, max_dim=2048)
    assert encoded is not None
    _data_url, reported_w, reported_h = encoded
    assert (reported_w, reported_h) == (2600, 1300)

    res = crop_image_file(src, 1950, 650, 650, 650)
    assert res["width"] == 650
    assert res["height"] == 650
    with Image.open(res["output_path"]) as cropped:
        assert cropped.size == (650, 650)
        assert cropped.getpixel((325, 325)) == (255, 40, 80, 255)


def test_crop_geometry_json_culling_translation_and_counts(tmp_path: Path) -> None:
    payload = {
        "shapes": [
            {"type": int(ShapeType.RECTANGLE), "data": [0, 0, 400, 300], "color": [12, 34, 56, 255]},
            # Completely outside crop [100, 50, 150, 150]
            {"type": int(ShapeType.RECTANGLE), "data": [20, 20, 10, 10], "color": [255, 0, 0, 255]},
            # Inside crop
            {"type": int(ShapeType.ROTATED_RECTANGLE), "data": [160, 110, 20, 20, 45], "color": [0, 255, 0, 255]},
            # Rotated ellipse crossing left edge of crop (x=95, rx=h=20, ry=w=10 -> touches x=100)
            {"type": int(ShapeType.ROTATED_ELLIPSE), "data": [95, 110, 10, 20, 90], "color": [0, 0, 255, 255]},
            # Zero alpha (ignored)
            {"type": int(ShapeType.RECTANGLE), "data": [150, 100, 20, 20], "color": [0, 0, 0, 0]},
        ]
    }
    src = tmp_path / "design.json"
    src.write_text(json.dumps(payload), encoding="utf-8")

    # mask_edge keeps both inside shape and edge-crossing ellipse
    res_edge = crop_geometry_json_file(src, 100, 50, 150, 150, mode="mask_edge")
    assert res_edge["ok"] is True
    assert res_edge["width"] == 150
    assert res_edge["height"] == 150
    assert res_edge["before_layers"] == 3
    assert res_edge["after_layers"] == 2
    assert res_edge["removed_layers"] == 1
    assert res_edge["boundary_mask_layers"] == 4
    assert res_edge["total_fh6_layers"] == 7
    assert res_edge["recommended_template"] == 100

    cropped_data = json.loads(Path(res_edge["output_path"]).read_text(encoding="utf-8"))
    assert cropped_data["shapes"][0]["data"] == [0, 0, 150, 150]
    assert cropped_data["shapes"][1]["data"][:2] == [60, 60]
    assert cropped_data["shapes"][2]["data"][:2] == [-5, 60]

    # inside_only drops the edge-crossing ellipse
    res_inside = crop_geometry_json_file(src, 100, 50, 150, 150, mode="inside_only")
    assert res_inside["after_layers"] == 1
    assert res_inside["total_fh6_layers"] == 6
    assert res_inside["recommended_template"] == 100


def test_crop_typecode_json_regenerates_boundary_masks(tmp_path: Path) -> None:
    from pixel_art_geometry import POSITION_SCALE, SIZE_SCALE
    from text.layer_masks import build_boundary_mask_shapes, partition_payload_shapes

    drawables = [
        {
            "type": 65637,
            "data": [round(50 * POSITION_SCALE, 4), round(50 * POSITION_SCALE, 4), round(20 * SIZE_SCALE, 4), round(20 * SIZE_SCALE, 4), 0, 0, 0],
            "color": [255, 255, 255, 255],
        },
        {
            "type": 65637,
            "data": [round(250 * POSITION_SCALE, 4), round(250 * POSITION_SCALE, 4), round(20 * SIZE_SCALE, 4), round(20 * SIZE_SCALE, 4), 0, 0, 0],
            "color": [255, 0, 0, 255],
        },
    ]
    payload = {
        "format": "fh6_text_typecode_v1",
        "coordinate_model": "scaled_trace",
        "width": 400,
        "height": 400,
        "shapes": drawables + build_boundary_mask_shapes(400, 400),
        "mask_metadata": {"drawable_count": 2, "boundary_mask_count": 4, "boundary_enabled": True},
    }
    src = tmp_path / "text_vinyl.json"
    src.write_text(json.dumps(payload), encoding="utf-8")

    res = crop_geometry_json_file(src, 200, 200, 120, 120, mode="mask_edge")
    assert res["before_layers"] == 2
    assert res["after_layers"] == 1
    assert res["boundary_mask_layers"] == 4
    assert res["total_fh6_layers"] == 5
    assert res["recommended_template"] == 100

    out_payload = json.loads(Path(res["output_path"]).read_text(encoding="utf-8"))
    out_drawables, out_masks = partition_payload_shapes(out_payload["shapes"])
    assert len(out_drawables) == 1
    assert out_drawables[0]["data"][:2] == [round(74.0 * POSITION_SCALE, 4), round(74.0 * POSITION_SCALE, 4)]
    assert len(out_masks) == 4
    assert out_payload["width"] == 120
    assert out_payload["height"] == 120


def test_crop_live_fh6_typecode_export_uses_yup_and_live_scale(tmp_path: Path) -> None:
    import app as app_mod
    from text.layer_masks import MASK_ROLE_BOUNDARY, boundary_mask_center_specs, shape_mask_role

    unit_scale = round(20.0 / 127.0, 6)
    payload = {
        "format": "fh6_typecode_json_export_v1",
        "shapes": [
            {
                "type": 1048677,
                "type_word": 0x0065,
                "data": [50.0, -50.0, unit_scale, unit_scale, 0.0, 0.0, 0],
                "color": [255, 255, 255, 255],
            },
            {
                "type": 1048677,
                "type_word": 0x0065,
                "data": [250.0, -250.0, unit_scale, unit_scale, 0.0, 0.0, 0],
                "color": [255, 0, 0, 255],
            },
        ],
    }
    bounds = app_mod.typecode_canvas_bounds(payload)
    assert bounds is not None
    min_x, min_y, _, _, _ = bounds
    src = tmp_path / "live_export.json"
    src.write_text(json.dumps(payload), encoding="utf-8")

    res = crop_geometry_json_file(src, 200, 200, 120, 120, mode="mask_edge")
    assert res["ok"] is True
    assert res["before_layers"] == 2
    assert res["after_layers"] == 1
    assert res["boundary_mask_layers"] == 4

    out_payload = json.loads(Path(res["output_path"]).read_text(encoding="utf-8"))
    kept_drawables = [s for s in out_payload["shapes"] if shape_mask_role(s) != MASK_ROLE_BOUNDARY]
    kept_masks = [s for s in out_payload["shapes"] if shape_mask_role(s) == MASK_ROLE_BOUNDARY]
    assert len(kept_drawables) == 1
    assert kept_drawables[0]["data"][:2] == [
        round(250.0 - (min_x + 200.0), 4),
        round(-250.0 + (min_y + 200.0), 4),
    ]
    assert len(kept_masks) == 4
    assert all(m["type"] == 1048677 for m in kept_masks)
    assert [m["data"][:2] for m in kept_masks] == [
        [float(cx), float(-cy)] for cx, cy, _, _ in boundary_mask_center_specs(120, 120)
    ]
