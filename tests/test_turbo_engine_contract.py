"""Contract & integration tests for the native GPU engine (forza-painter-turbo.exe)."""

from __future__ import annotations

import json
import subprocess
import sys
import threading
import time
from pathlib import Path

import cv2
import numpy as np
import pytest

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import generator_backend as gb  # noqa: E402
import ui_preferences as prefs_mod  # noqa: E402
from geometry_json import load_normalized_geometry  # noqa: E402
from region_painter.preview_renderer import _draw_shapes_to_canvas  # noqa: E402


class TestBackendEngineResolution:
    def test_default_build_command_stays_legacy_compatible(self, tmp_path):
        img = tmp_path / "logo.png"
        img.write_bytes(b"png")
        setting = gb.SettingProfile(
            index=1,
            source="bundled",
            path=tmp_path / "balanced.ini",
            label="1. balanced",
        )
        cmd_default = gb.build_generator_command(img, setting)
        assert cmd_default[0] == str(gb.GENERATOR_EXE)

    def test_resolve_turbo_and_fallback_when_missing(self, monkeypatch, tmp_path):
        fake_turbo = tmp_path / "forza-painter-turbo.exe"
        monkeypatch.setattr(gb, "TURBO_GENERATOR_EXE", fake_turbo)

        # Missing binary -> graceful fallback to legacy
        assert gb.turbo_generator_available() is False
        assert gb.resolve_generator_exe("turbo") == gb.GENERATOR_EXE
        assert gb.resolve_generator_exe("legacy") == gb.GENERATOR_EXE
        assert gb.resolve_generator_exe(None) == gb.GENERATOR_EXE

        # Present binary -> selects turbo when requested
        fake_turbo.write_bytes(b"MZ")
        assert gb.turbo_generator_available() is True
        assert gb.resolve_generator_exe("turbo") == fake_turbo
        assert gb.resolve_generator_exe("legacy") == gb.GENERATOR_EXE

        setting = gb.SettingProfile(
            index=1,
            source="bundled",
            path=tmp_path / "balanced.ini",
            label="1. balanced",
        )
        cmd_turbo = gb.build_generator_command(tmp_path / "a.png", setting, engine="turbo")
        assert cmd_turbo[0] == str(fake_turbo)


class TestEnginePreferences:
    def test_persists_and_validates_generator_engine(self, monkeypatch, tmp_path):
        pref_file = tmp_path / "ui_preferences.json"
        monkeypatch.setattr(prefs_mod, "PREFERENCES_PATH", pref_file)

        loaded = prefs_mod.load_ui_preferences()
        assert loaded["generator_engine"] == "turbo"

        prefs_mod.save_ui_preferences({"generator_engine": "legacy"})
        assert prefs_mod.load_ui_preferences()["generator_engine"] == "legacy"

        pref_file.write_text(json.dumps({"generator_engine": "invalid-engine"}), encoding="utf-8")
        assert prefs_mod.load_ui_preferences()["generator_engine"] == "turbo"


@pytest.mark.skipif(not gb.TURBO_GENERATOR_EXE.is_file(), reason="forza-painter-turbo.exe not built")
class TestTurboBinaryContracts:
    def test_cli_checkpoints_json_and_stdout_contract(self, tmp_path):
        img = np.zeros((256, 256, 3), dtype=np.uint8)
        cv2.circle(img, (128, 128), 80, (40, 180, 250), thickness=-1)
        cv2.rectangle(img, (20, 20), (100, 90), (220, 70, 50), thickness=-1)
        img_path = tmp_path / "sample.png"
        cv2.imwrite(str(img_path), img)

        ini_path = tmp_path / "test.ini"
        ini_path.write_text(
            "\n".join([
                "maxPreviewSize = 128",
                "maxResolution = 256",
                "randomSamples = 8192",
                "mutatedSamples = 512",
                "errorGridSize = 32",
                "previewEvery = 15",
                "saveAt = 15,30",
                "stopAt = 30",
            ]),
            encoding="utf-8",
        )
        out_prefix = tmp_path / "out_sample"
        prev_path = tmp_path / "preview.png"

        proc = subprocess.run(
            [
                str(gb.TURBO_GENERATOR_EXE),
                str(img_path),
                "-settings", str(ini_path),
                "-output", str(out_prefix),
                "-preview", str(prev_path),
                "-seed", "77",
            ],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=60,
        )
        assert proc.returncode == 0, proc.stderr

        stdout = proc.stdout
        assert "OpenCL: Selected device " in stdout
        assert "Loaded image:" in stdout
        assert "Settings:" in stdout
        assert "Scoring mode:" in stdout
        assert any(
            f"[30/30] Added {label} #30" in stdout
            for label in (
                "rotated ellipse",
                "rotated rectangle",
                "rotated triangle",
                "half circle",
                "right triangle",
                "quarter circle",
                "concave corner",
                "quarter arc",
                "radial gradient",
                "linear gradient",
            )
        )
        assert "FINISHED" in stdout

        ckpt15 = tmp_path / "out_sample.15.json"
        final_json = tmp_path / "out_sample.json"
        assert ckpt15.is_file()
        assert final_json.is_file()
        assert prev_path.is_file()

        norm15 = load_normalized_geometry(ckpt15)
        norm30 = load_normalized_geometry(final_json)
        assert len(norm15["shapes"]) == 16  # 1 bg + 15 ellipses
        assert len(norm30["shapes"]) == 31  # 1 bg + 30 ellipses

    def test_resume_preserves_prefix_immutably(self, tmp_path):
        img = np.full((256, 256, 3), 60, dtype=np.uint8)
        cv2.circle(img, (150, 150), 65, (230, 120, 40), thickness=-1)
        img_path = tmp_path / "resume_src.png"
        cv2.imwrite(str(img_path), img)

        prefix_shapes = [
            {"type": 1, "data": [0, 0, 256, 256], "color": [60, 60, 60, 255], "score": 0.0}
        ]
        for i in range(10):
            prefix_shapes.append(
                {
                    "type": 16,
                    "data": [30 + i * 5, 40 + i * 3, 18, 12, (i * 25) % 360],
                    "color": [100 + i * 10, 80, 200 - i * 8, 200],
                    "score": -10.0,
                }
            )
        resume_path = tmp_path / "resume.json"
        resume_path.write_text(json.dumps({"shapes": prefix_shapes}), encoding="utf-8")

        ini_path = tmp_path / "resume.ini"
        ini_path.write_text(
            "maxResolution = 256\nrandomSamples = 8192\nmutatedSamples = 256\nstopAt = 20\nsaveAt = 20\n",
            encoding="utf-8",
        )
        out_prefix = tmp_path / "resumed_out"
        proc = subprocess.run(
            [
                str(gb.TURBO_GENERATOR_EXE),
                str(img_path),
                "-settings", str(ini_path),
                "-resume", str(resume_path),
                "-output", str(out_prefix),
                "-seed", "99",
            ],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=60,
        )
        assert proc.returncode == 0, proc.stderr

        out_shapes = json.loads(out_prefix.with_suffix(".json").read_text(encoding="utf-8"))["shapes"]
        assert len(out_shapes) == 21
        assert out_shapes[:11] == prefix_shapes

    def test_resume_above_culling_threshold_never_alters_prefix(self, tmp_path):
        img = np.full((128, 128, 3), 50, dtype=np.uint8)
        cv2.circle(img, (64, 64), 50, (240, 200, 30), thickness=-1)
        img_path = tmp_path / "resume_cull_src.png"
        cv2.imwrite(str(img_path), img)

        # Put small shapes right behind a huge opaque cover; under -resume they MUST stay intact.
        prefix_shapes = [
            {"type": 1, "data": [0, 0, 128, 128], "color": [50, 50, 50, 255], "score": 0.0},
            {"type": 16, "data": [64, 64, 10, 10, 0], "color": [10, 20, 30, 255], "score": -1.0},
            {"type": 16, "data": [64, 64, 55, 55, 0], "color": [240, 200, 30, 255], "score": -2.0},
        ]
        resume_path = tmp_path / "resume_cull.json"
        resume_path.write_text(json.dumps({"shapes": prefix_shapes}), encoding="utf-8")

        ini_path = tmp_path / "resume_cull.ini"
        ini_path.write_text(
            "maxResolution = 128\nrandomSamples = 8192\nmutatedSamples = 128\nstopAt = 205\nsaveAt = 205\n",
            encoding="utf-8",
        )
        out_prefix = tmp_path / "resumed_cull_out"
        proc = subprocess.run(
            [
                str(gb.TURBO_GENERATOR_EXE),
                str(img_path),
                "-settings", str(ini_path),
                "-resume", str(resume_path),
                "-output", str(out_prefix),
                "-seed", "101",
            ],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=60,
        )
        assert proc.returncode == 0, proc.stderr
        assert "Recycled" not in proc.stdout

        out_shapes = json.loads(out_prefix.with_suffix(".json").read_text(encoding="utf-8"))["shapes"]
        assert out_shapes[:3] == prefix_shapes

    def test_locked_preview_never_aborts_generation(self, tmp_path):
        img = np.zeros((256, 256, 3), dtype=np.uint8)
        cv2.circle(img, (128, 128), 75, (50, 210, 120), thickness=-1)
        img_path = tmp_path / "locked_src.png"
        cv2.imwrite(str(img_path), img)

        ini_path = tmp_path / "locked.ini"
        ini_path.write_text(
            "\n".join([
                "maxPreviewSize = 128",
                "maxResolution = 256",
                "randomSamples = 8192",
                "mutatedSamples = 256",
                "previewEvery = 1",
                "saveAt = 40",
                "stopAt = 40",
            ]),
            encoding="utf-8",
        )
        out_prefix = tmp_path / "locked_out"
        prev_path = tmp_path / "albero.jpg.preview.png"
        # Pre-create and continuously poll/hold short read handles on preview file
        prev_path.write_bytes(b"seed")
        stop_evt = threading.Event()

        def _poller():
            while not stop_evt.is_set():
                try:
                    with open(prev_path, "rb") as fh:
                        _ = fh.read()
                        time.sleep(0.01)
                except OSError:
                    time.sleep(0.005)

        t = threading.Thread(target=_poller, daemon=True)
        t.start()
        try:
            proc = subprocess.run(
                [
                    str(gb.TURBO_GENERATOR_EXE),
                    str(img_path),
                    "-settings", str(ini_path),
                    "-output", str(out_prefix),
                    "-preview", str(prev_path),
                    "-seed", "55",
                ],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=60,
            )
        finally:
            stop_evt.set()
            t.join(timeout=2.0)

        assert proc.returncode == 0, proc.stderr
        assert "FINISHED" in proc.stdout
        assert len(load_normalized_geometry(out_prefix.with_suffix(".json"))["shapes"]) == 41

    @pytest.mark.parametrize("rot_deg", [0, 25, 90, 145, 270])
    def test_rotated_ellipse_orientation_matches_cv2(self, tmp_path, rot_deg):
        w, h = 256, 256
        shapes = [
            {"type": 1, "data": [0, 0, w, h], "color": [0, 0, 0, 255], "score": 0.0},
            {"type": 16, "data": [128, 128, 80, 25, rot_deg], "color": [255, 255, 255, 255], "score": -1.0},
        ]
        target_path = tmp_path / f"t_{rot_deg}.png"
        cv2.imwrite(str(target_path), np.zeros((h, w, 3), dtype=np.uint8))
        resume_path = tmp_path / f"s_{rot_deg}.json"
        resume_path.write_text(json.dumps({"shapes": shapes}), encoding="utf-8")
        prev_path = tmp_path / f"p_{rot_deg}.png"
        ini_path = tmp_path / f"i_{rot_deg}.ini"
        ini_path.write_text(f"maxResolution = {w}\nmaxPreviewSize = {w}\n", encoding="utf-8")

        proc = subprocess.run(
            [
                str(gb.TURBO_GENERATOR_EXE),
                str(target_path),
                "-settings", str(ini_path),
                "-resume", str(resume_path),
                "-preview", str(prev_path),
                "-render-only",
            ],
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert proc.returncode == 0, proc.stderr

        turbo_mask = cv2.imread(str(prev_path), cv2.IMREAD_COLOR)[:, :, 0] > 127
        cv_mask = _draw_shapes_to_canvas(cv2, np, shapes, w, h)[:, :, 0] > 127
        iou = float(np.sum(turbo_mask & cv_mask)) / float(np.sum(turbo_mask | cv_mask))
        assert iou > 0.96

    @pytest.mark.parametrize("rot_deg", [0, 30, 45, 90, 135, 270])
    def test_rotated_rectangle_orientation_matches_cv2_and_pillow(self, tmp_path, rot_deg):
        w, h = 256, 256
        shapes = [
            {"type": 1, "data": [0, 0, w, h], "color": [0, 0, 0, 255], "score": 0.0},
            {"type": 2, "data": [128, 128, 140, 44, rot_deg], "color": [255, 255, 255, 255], "score": -1.0},
            {"type": 16, "data": [36, 36, 22, 12, (rot_deg + 25) % 360], "color": [60, 200, 120, 255], "score": -1.0},
        ]
        target_path = tmp_path / f"tr_{rot_deg}.png"
        cv2.imwrite(str(target_path), np.zeros((h, w, 3), dtype=np.uint8))
        resume_path = tmp_path / f"sr_{rot_deg}.json"
        resume_path.write_text(json.dumps({"shapes": shapes}), encoding="utf-8")
        prev_path = tmp_path / f"pr_{rot_deg}.png"
        ini_path = tmp_path / f"ir_{rot_deg}.ini"
        ini_path.write_text(f"maxResolution = {w}\nmaxPreviewSize = {w}\n", encoding="utf-8")

        proc = subprocess.run(
            [
                str(gb.TURBO_GENERATOR_EXE),
                str(target_path),
                "-settings", str(ini_path),
                "-resume", str(resume_path),
                "-preview", str(prev_path),
                "-render-only",
            ],
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert proc.returncode == 0, proc.stderr

        turbo_bgr = cv2.imread(str(prev_path), cv2.IMREAD_COLOR)
        cv_bgr = _draw_shapes_to_canvas(cv2, np, shapes, w, h)
        turbo_mask = turbo_bgr[:, :, 0] > 127
        cv_mask = cv_bgr[:, :, 0] > 127
        iou = float(np.sum(turbo_mask & cv_mask)) / float(np.sum(turbo_mask | cv_mask))
        assert iou > 0.96

        # Also verify Pillow rotated-rect helper & Region Painter f32 mask parity
        from PIL import Image, ImageDraw
        from app import draw_preview_rotated_rect_pillow
        from region_painter.preview_renderer import _make_shape_mask_f32

        pil_img = Image.new("RGB", (w, h), (0, 0, 0))
        pil_draw = ImageDraw.Draw(pil_img)
        draw_preview_rotated_rect_pillow(pil_draw, 128, 128, 140, 44, rot_deg, (255, 255, 255), 1.0)
        pil_mask = np.array(pil_img)[:, :, 0] > 127
        rect_only_gpu = cv2.imread(str(prev_path), cv2.IMREAD_COLOR)[:, :, 2] > 200
        pil_iou = float(np.sum(rect_only_gpu & pil_mask)) / float(np.sum(rect_only_gpu | pil_mask))
        assert pil_iou > 0.94

        yy, xx = np.mgrid[0:h, 0:w]
        f32_mask = _make_shape_mask_f32(2, [128, 128, 140, 44, rot_deg], xx.astype(np.float32), yy.astype(np.float32))
        f32_iou = float(np.sum(rect_only_gpu & f32_mask)) / float(np.sum(rect_only_gpu | f32_mask))
        assert f32_iou > 0.99

    def test_shape_modes_and_mixed_resume(self, tmp_path):
        img = np.full((256, 256, 3), 30, dtype=np.uint8)
        cv2.rectangle(img, (24, 30), (140, 110), (230, 80, 40), thickness=-1)
        cv2.circle(img, (185, 175), 48, (40, 210, 140), thickness=-1)
        img_path = tmp_path / "mixed_src.png"
        cv2.imwrite(str(img_path), img)

        ini_path = tmp_path / "modes.ini"
        ini_path.write_text(
            "maxResolution = 256\nrandomSamples = 8192\nmutatedSamples = 256\nstopAt = 16\nsaveAt = 16\n",
            encoding="utf-8",
        )

        # 1. ellipses mode -> strictly type 16
        out_ell = tmp_path / "out_ell"
        p_ell = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_ell), "-shape-mode", "ellipses", "-seed", "11"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_ell.returncode == 0, p_ell.stderr
        s_ell = json.loads(out_ell.with_suffix(".json").read_text(encoding="utf-8"))["shapes"][1:]
        assert s_ell and all(s["type"] == 16 for s in s_ell)

        # 2. rectangles mode -> strictly type 2
        out_rect = tmp_path / "out_rect"
        p_rect = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_rect), "-shape-mode", "rectangles", "-seed", "11"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_rect.returncode == 0, p_rect.stderr
        s_rect = json.loads(out_rect.with_suffix(".json").read_text(encoding="utf-8"))["shapes"][1:]
        assert s_rect and all(s["type"] == 2 for s in s_rect)

        # 3. default (dynamic) -> mixes primitives and preserves mixed resume prefix
        out_dyn = tmp_path / "out_dyn"
        p_dyn = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_dyn), "-seed", "11"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_dyn.returncode == 0, p_dyn.stderr
        dyn_payload = json.loads(out_dyn.with_suffix(".json").read_text(encoding="utf-8"))
        dyn_types = {s["type"] for s in dyn_payload["shapes"][1:]}
        assert dyn_types <= {2, 4, 16, 32, 64, 65, 66, 67, 68, 69} and len(dyn_types) >= 2

        ini_resume = tmp_path / "modes_resume.ini"
        ini_resume.write_text(
            "maxResolution = 256\nrandomSamples = 8192\nmutatedSamples = 256\nstopAt = 22\nsaveAt = 22\n",
            encoding="utf-8",
        )
        out_res = tmp_path / "out_res"
        p_res = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_resume), "-resume", str(out_dyn.with_suffix(".json")), "-output", str(out_res), "-seed", "12"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_res.returncode == 0, p_res.stderr
        res_payload = json.loads(out_res.with_suffix(".json").read_text(encoding="utf-8"))
        assert len(res_payload["shapes"]) == 23
        assert res_payload["shapes"][:17] == dyn_payload["shapes"]

    def test_fh6_importer_handles_rotated_rectangle_type2(self):
        import fh6_typecode_import as imp

        rec = imp.legacy_geometry_shape(
            1,
            {"type": 2, "data": [320, 180, 127, 254, 35], "color": [10, 20, 30, 255]},
        )
        assert rec is not None
        assert rec["type_code"] == 1048677
        assert rec["shape_byte"] == 101
        assert rec["sx"] == pytest.approx(1.0)
        assert rec["sy"] == pytest.approx(2.0)
        assert rec["rotation"] == pytest.approx(325.0)


class TestEngineScopedPresets:
    def test_turbo_and_legacy_presets_are_strictly_scoped(self):
        turbo_profiles = gb.load_settings(gb.GENERATOR_ENGINE_TURBO)
        legacy_profiles = gb.load_settings(gb.GENERATOR_ENGINE_LEGACY)

        turbo_names = {p.path.name.lower() for p in turbo_profiles}
        legacy_names = {p.path.name.lower() for p in legacy_profiles}

        assert len(turbo_profiles) == 6
        assert len(legacy_profiles) == 7
        assert turbo_names.isdisjoint(legacy_names)
        assert legacy_names == gb.BUNDLED_LEGACY_PRESET_FILENAMES
        assert all(p.path.parent == gb.BUNDLED_TURBO_SETTINGS_DIR for p in turbo_profiles)

    def test_merged_settings_disables_progressive_when_custom_random_differs(self):
        turbo_profiles = gb.load_settings(gb.GENERATOR_ENGINE_TURBO)
        balanced = next(p for p in turbo_profiles if "balanced" in p.path.stem.lower())
        assert balanced.values.get("enableProgressiveSampling") == "true"

        unchanged = gb.merged_settings_values(
            balanced,
            {"randomSamples": balanced.values["randomSamples"]},
        )
        assert unchanged.get("enableProgressiveSampling") == "true"

        overridden = gb.merged_settings_values(
            balanced,
            {"randomSamples": "32000"},
        )
        assert overridden["randomSamples"] == "32000"
        assert overridden["enableProgressiveSampling"] == "false"

    def test_write_custom_settings_persists_turbo_and_opaque_overrides(self, monkeypatch, tmp_path):
        turbo_profiles = gb.load_settings(gb.GENERATOR_ENGINE_TURBO)
        balanced = next(p for p in turbo_profiles if "balanced" in p.path.stem.lower())
        monkeypatch.setattr(gb, "CUSTOM_SETTINGS_DIR", tmp_path / "custom")
        monkeypatch.setattr(gb, "USER_SETTINGS_DIR", tmp_path / "user")

        custom = gb.write_custom_settings(
            balanced,
            {
                "stopAt": "1200",
                "saveAt": "600,1200",
                "batchK": "4",
                "perceptualWeight": "0.85",
                "forceOpaqueShapes": "true",
            },
        )
        assert custom.values["batchK"] == "4"
        assert custom.values["perceptualWeight"] == "0.85"
        assert custom.values["forceOpaqueShapes"] == "true"
        written = gb.parse_settings(custom.path)
        assert written["batchK"] == "4"
        assert written["perceptualWeight"] == "0.85"
        assert written["forceOpaqueShapes"] == "true"

        user_ini = gb.write_user_settings_preset(
            balanced,
            {"batchK": "8", "perceptualWeight": "0.50", "forceOpaqueShapes": "true"},
            "custom_test",
        )
        assert user_ini.parent == tmp_path / "user"
        parsed_user = gb.parse_settings(user_ini)
        assert parsed_user["batchK"] == "8"
        assert parsed_user["perceptualWeight"] == "0.50"
        assert parsed_user["forceOpaqueShapes"] == "true"

    def test_turbo_presets_have_monotonic_progression_and_v4_keys(self):
        turbo_profiles = gb.load_settings(gb.GENERATOR_ENGINE_TURBO)
        assert len(turbo_profiles) == 6

        stop_ats = [int(p.values["stopAt"]) for p in turbo_profiles]
        resolutions = [int(p.values["maxResolution"]) for p in turbo_profiles]
        samples = [int(p.values["randomSamples"]) for p in turbo_profiles]
        perceptuals = [float(p.values["perceptualWeight"]) for p in turbo_profiles]

        assert stop_ats == [800, 1200, 1800, 2400, 2800, 2950]
        assert resolutions == sorted(resolutions)
        assert samples == sorted(samples)
        assert perceptuals == sorted(perceptuals)

        for p in turbo_profiles:
            for key in ("enableGradients", "enableSkew", "prunePasses", "postPolish"):
                assert key in p.values, f"missing {key} in {p.path.name}"

        assert turbo_profiles[0].values["prunePasses"] == "0"
        assert turbo_profiles[0].values["postPolish"] == "false"
        assert "balanced" in turbo_profiles[2].path.stem.lower()
        assert turbo_profiles[2].values["enableProgressiveSampling"] == "true"

    def test_turbo_binary_honors_ini_batch_k_and_cli_override(self, tmp_path):
        img = np.zeros((128, 128, 3), dtype=np.uint8)
        cv2.circle(img, (64, 64), 40, (30, 160, 240), thickness=-1)
        img_path = tmp_path / "batchk.png"
        cv2.imwrite(str(img_path), img)

        ini_path = tmp_path / "batchk.ini"
        ini_path.write_text(
            "maxResolution = 128\nrandomSamples = 16384\nmutatedSamples = 512\nbatchK = 1\nstopAt = 6\nsaveAt = 6\n",
            encoding="utf-8",
        )

        out_ini = tmp_path / "out_ini"
        p_ini = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_ini), "-seed", "5"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_ini.returncode == 0, p_ini.stderr
        assert "batchK=1" in p_ini.stdout

        out_cli = tmp_path / "out_cli"
        p_cli = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_cli), "-batch-k", "3", "-seed", "5"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_cli.returncode == 0, p_cli.stderr
        assert "batchK=3" in p_cli.stdout

    def test_turbo_binary_honors_ini_perceptual_weight_and_cli_override(self, tmp_path):
        img = np.full((128, 128, 3), 40, dtype=np.uint8)
        cv2.circle(img, (64, 64), 38, (230, 180, 40), thickness=-1)
        cv2.line(img, (20, 20), (108, 108), (20, 220, 240), thickness=3)
        img_path = tmp_path / "pweight.png"
        cv2.imwrite(str(img_path), img)

        ini_path = tmp_path / "pweight.ini"
        ini_path.write_text(
            "maxResolution = 128\nrandomSamples = 16384\nmutatedSamples = 512\nperceptualWeight = 0.65\nstopAt = 8\nsaveAt = 8\n",
            encoding="utf-8",
        )

        out_ini = tmp_path / "out_pw_ini"
        p_ini = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_ini), "-seed", "19"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_ini.returncode == 0, p_ini.stderr
        assert "perceptualWeight=0.65" in p_ini.stdout
        norm_ini = load_normalized_geometry(out_ini.with_suffix(".json"))
        assert len(norm_ini["shapes"]) == 9

        out_cli = tmp_path / "out_pw_cli"
        p_cli = subprocess.run(
            [str(gb.TURBO_GENERATOR_EXE), str(img_path), "-settings", str(ini_path), "-output", str(out_cli), "-perceptual-weight", "1.20", "-seed", "19"],
            capture_output=True, text=True, timeout=60,
        )
        assert p_cli.returncode == 0, p_cli.stderr
        assert "perceptualWeight=1.20" in p_cli.stdout
        norm_cli = load_normalized_geometry(out_cli.with_suffix(".json"))
        assert len(norm_cli["shapes"]) == 9
