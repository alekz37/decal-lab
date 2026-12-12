from __future__ import annotations

import json
from pathlib import Path

import ui_preferences


def test_ui_theme_preference_defaults_and_persistence(tmp_path: Path, monkeypatch) -> None:
    pref_file = tmp_path / "ui_preferences.json"
    monkeypatch.setattr(ui_preferences, "PREFERENCES_PATH", pref_file)

    loaded = ui_preferences.load_ui_preferences()
    assert loaded["ui_theme"] == "glass"

    loaded["ui_theme"] = "oled"
    ui_preferences.save_ui_preferences(loaded)

    reloaded = ui_preferences.load_ui_preferences()
    assert reloaded["ui_theme"] == "oled"

    pref_file.write_text(json.dumps({"ui_theme": "invalid_theme"}), encoding="utf-8")
    fallback = ui_preferences.load_ui_preferences()
    assert fallback["ui_theme"] == "glass"
