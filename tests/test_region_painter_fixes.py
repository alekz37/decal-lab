from __future__ import annotations

import json
import numpy as np
from PIL import Image

from region_painter.image_processor import mask_from_canvas_shapes
from region_painter.preview_renderer import prune_shapes_for_region
from region_painter.state_manager import StateManager


def test_mask_from_canvas_shapes_applies_rotated_exclude():
    # Include the whole 100x100 canvas, then exclude a rotated rect at center
    shapes = [
        {"tool": "rect", "exclude": False, "coords": [0, 0, 100, 100], "rotation": 0},
        {"tool": "rect", "exclude": True, "coords": [30, 40, 70, 60], "rotation": 45},
    ]
    mask = mask_from_canvas_shapes(shapes, width=100, height=100, scale=1.0)
    arr = np.array(mask)
    assert arr[5, 5] == 255
    assert arr[50, 50] == 0


def test_prune_shapes_for_region_keeps_elongated_rotated_ellipse():
    # Mask has a single pixel at (100, 160), which is outside unrotated rx=150, ry=10
    # around (100, 100), but inside when rotated 90 degrees!
    mask = Image.new("L", (220, 220), 0)
    mask.putpixel((100, 160), 255)

    shapes = [
        {"type": 1, "data": [0, 0, 220, 220], "color": [0, 0, 0, 255]},
        {"type": 16, "data": [100, 100, 150, 10, 90], "color": [255, 0, 0, 255]},
    ]
    kept, num_drawables = prune_shapes_for_region(shapes, mask, 220, 220)
    assert len(kept) == 2
    assert num_drawables == 1


def test_state_manager_restore_preserves_checkpoint_and_truncates_on_branch(tmp_path):
    work_dir = tmp_path / "work"
    ckpt_dir = work_dir / "checkpoints"
    ckpt_dir.mkdir(parents=True)

    ckpt1 = ckpt_dir / "pass1_attempt1.json"
    ckpt2 = ckpt_dir / "pass2_attempt1.json"
    ckpt1.write_text(json.dumps({"shapes": [{"pass": 1}]}), encoding="utf-8")
    ckpt2.write_text(json.dumps({"shapes": [{"pass": 2}]}), encoding="utf-8")

    sm = StateManager(work_dir)
    sm.init_first_pass("img.png", "s.ini", 3000, 100, 100, 1200, 500)
    sm.add_pass(None, 500, str(ckpt1), pass_num=1, attempt=1)
    sm.add_pass("m1.png", 300, str(ckpt2), pass_num=2, attempt=1)
    assert sm.used_layers == 800

    # Roll back to pass 1
    sm.restore_to_checkpoint(0)
    assert sm.used_layers == 500
    assert sm.base_json == str(work_dir / "base.json")
    assert (work_dir / "base.json").exists()

    # Branch a new pass 2 — discarded pass 2 must not remain or double-count
    ckpt2_b = ckpt_dir / "pass2_attempt2.json"
    ckpt2_b.write_text(json.dumps({"shapes": [{"pass": "2b"}]}), encoding="utf-8")
    sm.add_pass("m2.png", 200, str(ckpt2_b), pass_num=2, attempt=2)
    assert len(sm.passes) == 2
    assert sm.used_layers == 700


def test_finalize_region_pass_preserves_v4_shapes_and_no_duplicate_bg(tmp_path):
    from region_painter.workflow import finalize_region_pass

    target_png = tmp_path / "target.png"
    Image.new("RGB", (200, 200), (10, 20, 30)).save(target_png)

    bg = {"type": 1, "data": [100, 100, 200, 200], "color": [10, 20, 30, 255]}
    orig_drawables = [
        {"type": 1, "data": [50, 50, 40, 40], "color": [100, 0, 0, 255]},
        {"type": 64, "data": [60, 60, 30, 30, 15], "color": [0, 100, 0, 255]},
        {"type": 68, "data": [120, 120, 50, 50, 0], "color": [0, 0, 200, 180]},
    ]
    base_json = tmp_path / "base.json"
    backup_json = tmp_path / "_base_backup.json"
    backup_json.write_text(json.dumps({"shapes": [bg, *orig_drawables]}), encoding="utf-8")

    # Simulate 2 pruned drawables kept from base_json plus 2 newly generated v4 drawables
    new_v4 = [
        {"type": 65, "data": [140, 140, 40, 40, 90], "color": [255, 255, 0, 255]},
        {"type": 69, "data": [150, 150, 60, 40, 20, 0.2], "color": [0, 255, 255, 200]},
    ]
    exe_json = tmp_path / "region_pass2_out.json"
    exe_json.write_text(
        json.dumps({"shapes": [bg, orig_drawables[0], orig_drawables[1], *new_v4]}),
        encoding="utf-8",
    )

    sm = StateManager(tmp_path)
    sm.init_first_pass(str(target_png), "s.ini", 3000, 200, 200, 1000, len(orig_drawables))
    out_preview = tmp_path / "merged.png"
    info = finalize_region_pass(
        {
            "state": sm,
            "output_dir": str(tmp_path),
            "base_json": str(base_json),
            "backup_json": str(backup_json),
            "target_png": str(target_png),
            "preview_png": str(out_preview),
            "mask_png": "",
            "max_preview_size": 200,
            "region_target_stem": "region_pass2",
            "region_layers": 2,
            "num_pruned": 2,
        }
    )
    assert info["ok"] is True
    assert info["new_total"] == len(orig_drawables) + 2

    merged_shapes = json.loads(base_json.read_text(encoding="utf-8"))["shapes"]
    assert merged_shapes[0] == bg
    assert len(merged_shapes) == 1 + len(orig_drawables) + 2
    assert [s["type"] for s in merged_shapes[1:]] == [1, 64, 68, 65, 69]


def test_prune_shapes_counts_drawable_type1_and_excludes_bg():
    mask = Image.new("L", (200, 200), 255)
    shapes = [
        {"type": 1, "data": [100, 100, 200, 200], "color": [0, 0, 0, 255]},
        {"type": 1, "data": [50, 50, 30, 30], "color": [255, 0, 0, 255]},
        {"type": 68, "data": [100, 100, 40, 40, 0], "color": [0, 255, 0, 200]},
    ]
    kept, num_drawables = prune_shapes_for_region(shapes, mask, 200, 200)
    assert len(kept) == 3
    assert num_drawables == 2


def test_heatmap_supports_v4_shapes_and_skew():
    import cv2
    from scripts.heatmap import build_accumulator, render_preview

    shapes = [
        {"type": 1, "data": [100, 100, 200, 200], "color": [20, 20, 20, 255]},
        {"type": 2, "data": [60, 60, 40, 40, 0, 0.5], "color": [200, 50, 50, 255]},
        {"type": 64, "data": [140, 60, 40, 40, 0], "color": [50, 200, 50, 255]},
        {"type": 68, "data": [100, 140, 60, 60, 0], "color": [50, 50, 250, 128]},
    ]
    acc = build_accumulator(shapes, 200, 200, cv2, np)
    assert acc[60, 60] >= 1.0
    assert acc[65, 130] >= 1.0
    assert acc[140, 100] >= 1.0
    preview = render_preview(shapes, 200, 200, cv2, np)
    assert preview.shape == (200, 200, 3)
    # Center of semi-transparent radial gradient should blend toward (250, 50, 50) RGB == (50, 50, 250) BGR
    assert preview[140, 100, 0] > 100 and preview[140, 100, 0] < 200


def test_render_shapes_to_array_resizes_mismatched_target(tmp_path):
    from region_painter.preview_renderer import render_shapes_to_array

    target_png = tmp_path / "target_200.png"
    Image.new("RGB", (200, 200), (10, 20, 30)).save(target_png)
    shapes = [
        {"type": 1, "data": [0, 0, 100, 100], "color": [10, 20, 30, 255]},
        {"type": 1, "data": [50, 50, 40, 40], "color": [220, 40, 10, 255]},
    ]
    out = render_shapes_to_array(shapes, target_png)
    assert out is not None
    assert out.shape == (100, 100, 3)
    # BGR pixel at center should reflect overlaid red shape (220, 40, 10 RGB -> 10, 40, 220 BGR)
    assert int(out[50, 50, 2]) > 200


def test_finalize_first_pass_ignores_state_and_backup_json(tmp_path):
    import json
    import os
    from region_painter.state_manager import StateManager
    from region_painter.workflow import finalize_first_pass

    target_png = tmp_path / "target.png"
    Image.new("RGB", (100, 100), (10, 20, 30)).save(target_png)

    output_dir = tmp_path / "out"
    output_dir.mkdir()
    real_json = output_dir / "target.json"
    real_json.write_text(
        json.dumps(
            {
                "shapes": [
                    {"type": 1, "data": [0, 0, 100, 100], "color": [10, 20, 30, 255]},
                    {"type": 1, "data": [50, 50, 20, 20], "color": [200, 40, 40, 255]},
                ]
            }
        ),
        encoding="utf-8",
    )
    os.utime(real_json, (1000, 1000))

    for stale_name in ("state.json", "_base_backup.json", "pruned_target.json"):
        stale = output_dir / stale_name
        stale.write_text('{"corrupt_meta": true}', encoding="utf-8")
        os.utime(stale, (2000, 2000))

    state = StateManager(tmp_path)
    prep = {
        "output_dir": output_dir,
        "base_json": output_dir / "base.json",
        "target_png": target_png,
        "preview_png": output_dir / "preview.png",
        "max_preview_size": 100,
        "state": state,
    }
    res = finalize_first_pass(prep)
    assert res["ok"] is True
    assert res["layers"] == 1
    assert (output_dir / "base.json").is_file()
