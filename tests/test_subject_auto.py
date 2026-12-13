"""Unit & contract tests for Turbo Subject Focus auto-detail resolver and backend flags."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import generator_backend as gb  # noqa: E402
from preprocess.subject_auto import (  # noqa: E402
    compute_auto_subject_detail,
    resolve_subject_detail_values,
)


def test_auto_detail_adapts_across_all_bundled_turbo_presets():
    turbo_profiles = gb.load_settings(engine=gb.GENERATOR_ENGINE_TURBO)
    assert len(turbo_profiles) >= 6

    results = {}
    for prof in turbo_profiles:
        res = compute_auto_subject_detail(prof.values, mask_coverage=0.35)
        assert 1.00 <= res["subject_detail"] <= 3.50
        assert 0.20 <= res["bg_detail"] <= 1.00
        assert res["subject_detail"] > res["bg_detail"]
        results[prof.path.name] = res

    draft = compute_auto_subject_detail({"stopAt": "800", "perceptualWeight": "0.0"}, mask_coverage=0.35)
    master = compute_auto_subject_detail(
        {"stopAt": "2950", "perceptualWeight": "0.75", "maxResolution": "3000", "batchK": "1"},
        mask_coverage=0.35,
    )
    # Lower layer budget concentrates more heavily on subject vs background.
    assert draft["ratio"] > master["ratio"]
    assert master["bg_detail"] > draft["bg_detail"]


def test_auto_mode_reacts_to_setting_changes_while_manual_stays_locked():
    low_layers = {"stopAt": "900", "perceptualWeight": "0.45", "maxResolution": "1600", "batchK": "0"}
    high_layers = {"stopAt": "2800", "perceptualWeight": "0.65", "maxResolution": "2560", "batchK": "1"}

    auto_low = resolve_subject_detail_values({"enabled": True, "mode": "auto"}, low_layers, mask_coverage=0.30)
    auto_high = resolve_subject_detail_values({"enabled": True, "mode": "auto"}, high_layers, mask_coverage=0.30)
    assert auto_low["mode"] == "auto"
    assert auto_low != auto_high
    assert auto_high["bg_detail"] > auto_low["bg_detail"]

    # Manual mode ignores preset/custom changes and coverage completely.
    manual_payload = {
        "enabled": True,
        "mode": "manual",
        "subject_detail": 2.75,
        "bg_detail": 0.30,
    }
    manual_low = resolve_subject_detail_values(manual_payload, low_layers, mask_coverage=0.10)
    manual_high = resolve_subject_detail_values(manual_payload, high_layers, mask_coverage=0.85)
    assert manual_low["subject_detail"] == 2.75
    assert manual_low["bg_detail"] == 0.30
    assert manual_high["subject_detail"] == 2.75
    assert manual_high["bg_detail"] == 0.30


def test_auto_detail_adapts_to_extreme_subject_coverage():
    base = {"stopAt": "1800", "perceptualWeight": "0.45"}
    tiny = compute_auto_subject_detail(base, mask_coverage=0.05)
    medium = compute_auto_subject_detail(base, mask_coverage=0.35)
    huge = compute_auto_subject_detail(base, mask_coverage=0.90)
    assert tiny["subject_detail"] > medium["subject_detail"] > huge["subject_detail"]
    assert tiny["bg_detail"] >= medium["bg_detail"]


def test_build_generator_command_emits_subject_flags_only_for_turbo(tmp_path):
    img = tmp_path / "car.png"
    img.write_bytes(b"png")
    mask = tmp_path / "car.auto.png"
    mask.write_bytes(b"png")
    setting = gb.SettingProfile(
        index=1,
        source="bundled",
        path=tmp_path / "balanced.ini",
        label="1. balanced",
    )

    turbo_cmd = gb.build_generator_command(
        img,
        setting,
        engine=gb.GENERATOR_ENGINE_TURBO,
        subject_mask_path=mask,
        subject_detail=2.15,
        bg_detail=0.45,
    )
    if gb.turbo_generator_available():
        assert "-subject-mask" in turbo_cmd
        assert str(mask) in turbo_cmd
        assert "-subject-detail" in turbo_cmd
        assert "2.15" in turbo_cmd
        assert "-bg-detail" in turbo_cmd
        assert "0.45" in turbo_cmd

    legacy_cmd = gb.build_generator_command(
        img,
        setting,
        engine=gb.GENERATOR_ENGINE_LEGACY,
        subject_mask_path=mask,
        subject_detail=2.15,
        bg_detail=0.45,
    )
    assert "-subject-mask" not in legacy_cmd
    assert "-subject-detail" not in legacy_cmd
    assert "-bg-detail" not in legacy_cmd
