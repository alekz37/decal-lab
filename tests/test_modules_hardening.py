"""Regression tests for Region Painter and Text-to-Vinyl hardening fixes."""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path
from unittest.mock import patch

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))


def test_walk_skeleton_branch_terminates_on_closed_loop() -> None:
    from text.stroke_trace import _extract_skeleton_branches, _walk_skeleton_branch

    # Construct a chamfered ring where every node has exact degree 2 in 8-connectivity.
    ring = {
        (1, 0), (2, 0), (3, 0),
        (4, 1), (4, 2), (4, 3),
        (3, 4), (2, 4), (1, 4),
        (0, 3), (0, 2), (0, 1),
    }
    path = _walk_skeleton_branch((1, 0), (2, 0), ring)
    assert path[0] == (1, 0)
    assert path[-1] == (1, 0)
    assert len(path) == len(ring) + 1

    branches = _extract_skeleton_branches(ring)
    assert branches


def test_closed_loop_glyphs_in_overlap_mode() -> None:
    from text.fonts import find_font_for_text
    from text.geometry import render_text_mask
    from text.stroke_trace import fit_stroke_rectangles_from_mask

    for ch in ("O", "0", "D", "口", "日", "ロ"):
        try:
            font = find_font_for_text(ch)
        except FileNotFoundError:
            continue
        mask = render_text_mask(ch, font_path=font, font_size=72)
        rects = fit_stroke_rectangles_from_mask(mask, prefer_overlap=True)
        assert isinstance(rects, list)


def test_stroke_rect_caches_trig_and_circular_mean() -> None:
    from text.stroke_trace import StrokeRect, _circular_mean_deg_180, _strokes_can_merge

    r1 = StrokeRect(cx=10.0, cy=10.0, length=20.0, width=4.0, rotation_deg=178.0)
    r2 = StrokeRect(cx=25.0, cy=10.0, length=20.0, width=4.0, rotation_deg=2.0)
    assert math.isclose(r1._cos_t, math.cos(math.radians(178.0)))
    assert math.isclose(r1._sin_t, math.sin(math.radians(178.0)))
    assert _circular_mean_deg_180(178.0, 2.0) < 1.0 or _circular_mean_deg_180(178.0, 2.0) > 179.0
    assert _strokes_can_merge(r1, r2, stroke_w=4.0)


def test_find_font_for_text_passes_fonts_and_rejects_zero_coverage() -> None:
    from text.fonts import DiscoveredFont, FontRecommendation, find_font_for_text

    f1 = DiscoveredFont("ZeroCov", Path("C:/Windows/Fonts/zero.ttf"), ("latin",), 150)
    f2 = DiscoveredFont("GoodCov", Path("C:/Windows/Fonts/good.ttf"), ("cjk", "sc"), 100)
    captured: dict = {}

    def fake_recommend(text: str, script=None, *, fonts=None):
        captured["fonts"] = fonts
        return FontRecommendation(font=f1, covered=0, total=len(text))

    with (
        patch("text.fonts.discover_cjk_fonts", return_value=(f1, f2)),
        patch("text.fonts.recommend_font_for_text", side_effect=fake_recommend),
        patch("text.fonts._font_covers_text", side_effect=lambda f, _t: f is f2),
    ):
        chosen = find_font_for_text("日本語")

    assert captured["fonts"] == (f1, f2)
    assert chosen == f2.path


def test_finalize_region_pass_empty_output_preserves_state(tmp_path: Path) -> None:
    from region_painter.state_manager import StateManager
    from region_painter.workflow import finalize_region_pass

    target_png = tmp_path / "target.png"
    Image.new("RGB", (64, 64), (10, 20, 30)).save(target_png)
    base_json = tmp_path / "base.json"
    orig_payload = {"shapes": [{"type": 1, "data": [32, 32, 64, 64], "color": [0, 0, 0, 255]}]}
    base_json.write_text(json.dumps(orig_payload), encoding="utf-8")
    backup_json = tmp_path / "_base_backup.json"
    backup_json.write_text(json.dumps(orig_payload), encoding="utf-8")

    sm = StateManager(tmp_path)
    sm.init_first_pass(str(target_png), "s.ini", 1000, 64, 64, 1200, 500)
    sm.save()

    info = finalize_region_pass(
        {
            "state": sm,
            "output_dir": str(tmp_path),
            "base_json": str(base_json),
            "backup_json": str(backup_json),
            "target_png": str(target_png),
            "preview_png": str(tmp_path / "preview.png"),
            "mask_png": "",
            "max_preview_size": 64,
            "region_target_stem": "missing_pass",
            "region_layers": 5,
            "num_pruned": 0,
        }
    )
    assert info["ok"] is False
    assert json.loads(base_json.read_text(encoding="utf-8")) == orig_payload
    assert len(sm.passes) == 0


def test_finalize_region_pass_handles_occlusion_compaction(tmp_path: Path) -> None:
    from region_painter.state_manager import StateManager
    from region_painter.workflow import finalize_region_pass

    target_png = tmp_path / "target.png"
    Image.new("RGB", (100, 100), (0, 0, 0)).save(target_png)

    bg = {"type": 1, "data": [50, 50, 100, 100], "color": [0, 0, 0, 255]}
    s1 = {"type": 1, "data": [20, 20, 10, 10], "color": [255, 0, 0, 255]}
    s2 = {"type": 1, "data": [40, 40, 10, 10], "color": [0, 255, 0, 255]}
    s3 = {"type": 1, "data": [60, 60, 10, 10], "color": [0, 0, 255, 255]}
    new1 = {"type": 16, "data": [75, 75, 8, 8, 0], "color": [255, 255, 0, 255]}

    backup_json = tmp_path / "_base_backup.json"
    backup_json.write_text(json.dumps({"shapes": [bg, s1, s2, s3]}), encoding="utf-8")
    pruned_json = tmp_path / "pruned_pass2.json"
    pruned_json.write_text(json.dumps({"shapes": [bg, s1, s2, s3]}), encoding="utf-8")
    base_json = tmp_path / "base.json"
    # Compaction dropped s1, s2 leaving only s3 + new1 (len=2 < num_pruned=3)
    exe_json = tmp_path / "region_pass2_attempt1.json"
    exe_json.write_text(json.dumps({"shapes": [bg, s3, new1]}), encoding="utf-8")

    sm = StateManager(tmp_path)
    sm.init_first_pass(str(target_png), "s.ini", 1000, 100, 100, 1200, 500)
    info = finalize_region_pass(
        {
            "state": sm,
            "output_dir": str(tmp_path),
            "base_json": str(base_json),
            "backup_json": str(backup_json),
            "pruned_json": str(pruned_json),
            "target_png": str(target_png),
            "preview_png": str(tmp_path / "preview.png"),
            "mask_png": "",
            "max_preview_size": 100,
            "region_target_stem": "region_pass2_attempt1",
            "region_layers": 2,
            "num_pruned": 3,
        }
    )
    assert info["ok"] is True
    assert info["added_layers"] == 1
    merged = json.loads(base_json.read_text(encoding="utf-8"))["shapes"]
    assert new1 in merged


def test_restore_checkpoint_missing_file_returns_false(tmp_path: Path) -> None:
    from region_painter.state_manager import StateManager
    from region_painter.workflow import restore_checkpoint

    base_json = tmp_path / "base.json"
    orig = {"shapes": [{"type": 1, "data": [0, 0, 10, 10], "color": [0, 0, 0, 255]}]}
    base_json.write_text(json.dumps(orig), encoding="utf-8")

    sm = StateManager(tmp_path)
    sm.init_first_pass("img.png", "s.ini", 1000, 10, 10, 1200, 500)
    sm.base_json = str(base_json)
    sm.add_pass(None, 10, str(tmp_path / "missing_ckpt.json"), pass_num=1, attempt=1)

    res = restore_checkpoint(tmp_path, 0)
    assert res["ok"] is False
    assert json.loads(base_json.read_text(encoding="utf-8")) == orig


def test_image_processor_normalizes_inverted_coords_and_multiplies_alpha(tmp_path: Path) -> None:
    from region_painter.image_processor import apply_selection_mask, mask_from_canvas_shapes

    mask = mask_from_canvas_shapes(
        [
            {"tool": "rect", "exclude": False, "coords": [40, 40, 10, 10]},
            {"tool": "ellipse", "exclude": False, "coords": [90, 90, 60, 60]},
        ],
        width=100,
        height=100,
        scale=1.0,
    )
    arr = np.array(mask)
    assert arr[25, 25] == 255
    assert arr[75, 75] == 255

    src = tmp_path / "src.png"
    dst = tmp_path / "dst.png"
    Image.new("RGBA", (20, 20), (255, 0, 0, 200)).save(src)
    sel = Image.new("L", (20, 20), 128)
    apply_selection_mask(src, sel, dst)
    out = np.array(Image.open(dst))
    assert 98 <= int(out[10, 10, 3]) <= 102


def test_mask_overflow_bitmap_with_margin_matches_eroded_border() -> None:
    from text.mask_polish import build_overflow_bitmap

    ideal = Image.new("L", (16, 16), 255)
    coverage = Image.new("L", (16, 16), 255)
    overflow = build_overflow_bitmap(ideal, coverage, margin=1)
    arr = np.array(overflow)
    # 1px border eroded out of ideal => overflow at border, 0 in center.
    assert arr[0, 0] == 255
    assert arr[8, 8] == 0


def test_layer_masks_caps_total_shapes_to_max_geometry_shapes() -> None:
    from text.layer_masks import (
        MASK_ROLE_POLISH,
        MAX_GEOMETRY_SHAPES,
        TextMaskOptions,
        append_text_masks_to_payload,
        make_fh6_mask_shape,
    )

    existing = [make_fh6_mask_shape(0, 0, 2, 2, mask_role=MASK_ROLE_POLISH) for _ in range(10)]
    drawables = [{"type": 1, "data": [i, i, 2, 2], "color": [255, 255, 255, 255]} for i in range(MAX_GEOMETRY_SHAPES)]
    mask = Image.new("L", (32, 32), 0)
    ImageDraw.Draw(mask).rectangle([4, 4, 20, 20], fill=255)

    updated = append_text_masks_to_payload(
        {"shapes": drawables + existing},
        mask,
        trace_rectangles=[(4, 4, 20, 20)],
        options=TextMaskOptions(include_boundary_masks=True, include_polish_masks=True),
    )
    assert len(updated["shapes"]) <= MAX_GEOMETRY_SHAPES


def test_forza_latin_re_allows_whitespace_and_cli_list_fonts_without_output() -> None:
    from text.cli import main as cli_main
    from text.forza_fonts import is_forza_latin_text

    assert is_forza_latin_text("HELLO\nWORLD\t!")
    assert is_forza_latin_text("A\r\nB")
    rc = cli_main(["--list-fonts"])
    assert rc in (0, 1)


def test_curved_trace_half_circle_range() -> None:
    from text.curved_trace import _rectangle_to_curved_shape

    codes = {"square": 1, "half_circle": 2, "circle": 3, "rounded_square": 4, "ellipse": 5}
    shape = _rectangle_to_curved_shape((0, 0, 20, 10), (255, 255, 255, 255), codes)
    assert shape["type"] == codes["half_circle"]


def test_resolve_cell_size_supports_min_cell_size_and_mask() -> None:
    from text.geometry import resolve_cell_size_for_layer_budget
    from text.layer_masks import TextMaskOptions

    mask = Image.new("L", (64, 32), 0)
    ImageDraw.Draw(mask).rectangle([8, 8, 56, 24], fill=255)
    cell, count = resolve_cell_size_for_layer_budget(
        "X",
        max_layers=100,
        min_cell_size=4,
        mask=mask,
        mask_options=TextMaskOptions(include_boundary_masks=False, include_polish_masks=False),
    )
    assert cell >= 4
    assert count >= 1


def test_render_text_mask_rtl_produces_image() -> None:
    from text.fonts import find_font_for_text
    from text.geometry import render_text_mask
    from text.layout import WRITING_MODE_HORIZONTAL_RTL

    font = find_font_for_text("AB")
    ltr = render_text_mask("AB", font_path=font, font_size=48, layout="horizontal-ltr")
    rtl = render_text_mask("AB", font_path=font, font_size=48, layout=WRITING_MODE_HORIZONTAL_RTL)
    assert ltr.size[0] > 0 and rtl.size[0] > 0
