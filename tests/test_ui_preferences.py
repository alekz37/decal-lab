from __future__ import annotations

import json

import pytest

import ui_preferences
from ui_preferences import load_ui_preferences, save_ui_preferences


@pytest.fixture
def prefs_file(tmp_path, monkeypatch):
    path = tmp_path / "settings" / "ui_preferences.json"
    monkeypatch.setattr(ui_preferences, "PREFERENCES_PATH", path)
    return path


class TestDefaults:
    def test_missing_file_yields_defaults(self, prefs_file):
        prefs = load_ui_preferences()
        assert prefs["generator_gpu_device"] == ""
        assert prefs["generator_parallel_jobs"] == 1
        assert prefs["first_run_complete"] is False
        assert prefs["ui_language"] == ""

    def test_unreadable_file_yields_defaults(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text("{ not json", encoding="utf-8")
        assert load_ui_preferences()["generator_parallel_jobs"] == 1


class TestGeneratorGpuDevice:
    def test_roundtrip(self, prefs_file):
        save_ui_preferences({"generator_gpu_device": "amd|Card|8192|32|0"})
        assert load_ui_preferences()["generator_gpu_device"] == "amd|Card|8192|32|0"

    def test_null_becomes_empty_string(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text(json.dumps({"generator_gpu_device": None}), encoding="utf-8")
        assert load_ui_preferences()["generator_gpu_device"] == ""


class TestGeneratorParallelJobs:
    def test_roundtrip(self, prefs_file):
        save_ui_preferences({"generator_parallel_jobs": 3})
        assert load_ui_preferences()["generator_parallel_jobs"] == 3

    def test_zero_and_negative_clamp_to_one(self, prefs_file):
        for stored in (0, -5):
            save_ui_preferences({"generator_parallel_jobs": stored})
            assert load_ui_preferences()["generator_parallel_jobs"] == 1

    def test_string_value_is_coerced(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text(json.dumps({"generator_parallel_jobs": "2"}), encoding="utf-8")
        assert load_ui_preferences()["generator_parallel_jobs"] == 2

    def test_garbage_value_falls_back_to_one(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text(json.dumps({"generator_parallel_jobs": "lots"}), encoding="utf-8")
        assert load_ui_preferences()["generator_parallel_jobs"] == 1

    def test_unknown_keys_survive_a_save(self, prefs_file):
        save_ui_preferences({"generator_parallel_jobs": 2, "future_setting": "keep me"})
        assert load_ui_preferences()["future_setting"] == "keep me"


class TestUiLanguage:
    def test_roundtrip(self, prefs_file):
        save_ui_preferences({"ui_language": "zh"})
        assert load_ui_preferences()["ui_language"] == "zh"

    def test_missing_yields_empty(self, prefs_file):
        assert load_ui_preferences()["ui_language"] == ""

    def test_unsupported_falls_back_to_empty(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text(json.dumps({"ui_language": "klingon"}), encoding="utf-8")
        assert load_ui_preferences()["ui_language"] == ""

    def test_empty_string_stays_empty(self, prefs_file):
        save_ui_preferences({"ui_language": ""})
        assert load_ui_preferences()["ui_language"] == ""


class TestUiGlassMode:
    def test_missing_yields_full(self, prefs_file):
        assert load_ui_preferences()["ui_glass_mode"] == "full"

    def test_roundtrip_eco(self, prefs_file):
        save_ui_preferences({"ui_glass_mode": "eco"})
        assert load_ui_preferences()["ui_glass_mode"] == "eco"

    def test_invalid_falls_back_to_full(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text(json.dumps({"ui_glass_mode": "neon"}), encoding="utf-8")
        assert load_ui_preferences()["ui_glass_mode"] == "full"


class TestWindowGeometryPreferences:
    def test_defaults_are_none_and_not_maximized(self, prefs_file):
        prefs = load_ui_preferences()
        assert prefs["window_width"] is None
        assert prefs["window_height"] is None
        assert prefs["window_x"] is None
        assert prefs["window_y"] is None
        assert prefs["window_maximized"] is False

    def test_roundtrip_and_sanitization(self, prefs_file):
        save_ui_preferences(
            {
                "window_width": 1240,
                "window_height": 740,
                "window_x": -100,
                "window_y": 24,
                "window_maximized": True,
            }
        )
        loaded = load_ui_preferences()
        assert loaded["window_width"] == 1240
        assert loaded["window_height"] == 740
        assert loaded["window_x"] == -100
        assert loaded["window_y"] == 24
        assert loaded["window_maximized"] is True

    def test_invalid_sizes_and_bools_are_rejected(self, prefs_file):
        prefs_file.parent.mkdir(parents=True)
        prefs_file.write_text(
            json.dumps(
                {
                    "window_width": -50,
                    "window_height": True,
                    "window_x": False,
                    "window_y": "bad",
                    "window_maximized": 1,
                }
            ),
            encoding="utf-8",
        )
        loaded = load_ui_preferences()
        assert loaded["window_width"] is None
        assert loaded["window_height"] is None
        assert loaded["window_x"] is None
        assert loaded["window_y"] is None
        assert loaded["window_maximized"] is True
