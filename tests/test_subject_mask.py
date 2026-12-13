"""Tests for subject mask detection, editing persistence, and Turbo GPU integration."""

from __future__ import annotations

import base64
import json
import subprocess
import sys
from pathlib import Path

import cv2
import numpy as np
import pytest

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import generator_backend as gb  # noqa: E402
from preprocess.subject_mask import (  # noqa: E402
    detect_subject_mask,
    reset_subject_mask,
    resolve_effective_subject_mask,
    save_edited_subject_mask,
)


def _write_synthetic_subject_image(path: Path, *, with_alpha: bool = False) -> None:
    h, w = 96, 96
    if with_alpha:
        img = np.zeros((h, w, 4), dtype=np.uint8)
        img[:, :, :3] = (42, 46, 52)
        img[8:88, 8:88, 3] = 255
        cv2.circle(img, (48, 48), 20, (40, 70, 235, 255), -1)
    else:
        img = np.full((h, w, 3), (42, 46, 52), dtype=np.uint8)
        cv2.circle(img, (48, 48), 20, (40, 70, 235), -1)
    cv2.imwrite(str(path), img)


def test_cv_fallback_detects_central_subject_and_handles_edits(tmp_path):
    img_path = tmp_path / "hero.png"
    masks_dir = tmp_path / "masks"
    models_dir = tmp_path / "models"
    _write_synthetic_subject_image(img_path, with_alpha=False)

    res = detect_subject_mask(
        img_path,
        allow_download=False,
        masks_dir=masks_dir,
        models_dir=models_dir,
    )
    assert res["ok"] is True
    assert res["edited"] is False
    assert res["method"] == "fallback_cv"
    assert 0.05 < res["coverage"] < 0.70
    assert res["mask_data_url"].startswith("data:image/png;base64,")
    assert res["overlay_data_url"].startswith("data:image/png;base64,")

    mask = cv2.imread(res["mask_path"], cv2.IMREAD_GRAYSCALE)
    assert mask is not None and mask.shape == (96, 96)
    center_val = float(mask[40:56, 40:56].mean())
    corner_val = float(mask[0:12, 0:12].mean())
    assert center_val > corner_val + 80.0

    # Save manual edit (upper-left square only) and confirm resolve prefers edited mask.
    edited = np.zeros((96, 96), dtype=np.uint8)
    edited[4:28, 4:28] = 255
    ok, enc = cv2.imencode(".png", edited)
    assert ok
    b64 = "data:image/png;base64," + base64.b64encode(enc.tobytes()).decode("ascii")

    save_res = save_edited_subject_mask(img_path, b64, feather_px=2, masks_dir=masks_dir)
    assert save_res["ok"] is True
    assert save_res["edited"] is True
    assert save_res["method"] == "edited"

    eff = resolve_effective_subject_mask(
        img_path, allow_download=False, masks_dir=masks_dir, models_dir=models_dir
    )
    assert eff["edited"] is True
    assert eff["mask_path"] == save_res["mask_path"]

    # Reset deletes edited mask and falls back to auto mask.
    reset_res = reset_subject_mask(
        img_path, allow_download=False, masks_dir=masks_dir, models_dir=models_dir
    )
    assert reset_res["ok"] is True
    assert reset_res["edited"] is False
    assert reset_res["mask_path"] == res["auto_mask_path"]


def test_transparent_rgba_zeroes_transparent_margin_in_mask(tmp_path):
    img_path = tmp_path / "sprite.png"
    masks_dir = tmp_path / "masks"
    models_dir = tmp_path / "models"
    _write_synthetic_subject_image(img_path, with_alpha=True)

    res = detect_subject_mask(
        img_path,
        allow_download=False,
        masks_dir=masks_dir,
        models_dir=models_dir,
    )
    assert res["ok"] is True
    mask = cv2.imread(res["mask_path"], cv2.IMREAD_GRAYSCALE)
    assert mask is not None
    # Transparent border (0..7) must be strictly zero.
    assert int(mask[:8, :].max()) == 0
    assert int(mask[:, :8].max()) == 0


def test_turbo_exe_runs_end_to_end_with_subject_mask(tmp_path):
    if not gb.turbo_generator_available():
        pytest.skip("forza-painter-turbo.exe not present")

    img_path = tmp_path / "scene.png"
    _write_synthetic_subject_image(img_path, with_alpha=False)
    mask_res = detect_subject_mask(
        img_path,
        allow_download=False,
        masks_dir=tmp_path / "masks",
        models_dir=tmp_path / "models",
    )
    assert mask_res["ok"] is True

    ini_path = tmp_path / "test_turbo.ini"
    ini_path.write_text(
        "\n".join(
            [
                "maxPreviewSize = 128",
                "maxResolution = 128",
                "mutatedSamples = 512",
                "randomSamples = 16384",
                "errorGridSize = 32",
                "perceptualWeight = 0.45",
                "shapeMode = dynamic",
                "batchK = 2",
                "prunePasses = 0",
                "postPolish = false",
                "saveEvery = 30",
                "saveAt = 30",
                "stopAt = 30",
            ]
        )
        + "\n",
        encoding="utf-8",
    )

    out_prefix = tmp_path / "out" / "scene"
    preview_path = tmp_path / "out" / "scene.preview.png"
    cmd = [
        str(gb.TURBO_GENERATOR_EXE),
        str(img_path),
        "-settings",
        str(ini_path),
        "-output",
        str(out_prefix),
        "-preview",
        str(preview_path),
        "-subject-mask",
        str(mask_res["mask_path"]),
        "-subject-detail",
        "2.20",
        "-bg-detail",
        "0.40",
        "-seed",
        "7",
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    assert proc.returncode == 0, f"Turbo failed: {proc.stderr}\n{proc.stdout}"
    assert "subjectFocus=on subjectDetail=2.20 bgDetail=0.40" in proc.stdout
    out_json = Path(f"{out_prefix}.json")
    assert out_json.is_file()
    payload = json.loads(out_json.read_text(encoding="utf-8"))
    # Background + 30 generated shapes = 31 entries under "shapes"
    assert isinstance(payload, dict) and isinstance(payload.get("shapes"), list)
    assert len(payload["shapes"]) == 31
