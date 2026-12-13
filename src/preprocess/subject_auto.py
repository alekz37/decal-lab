"""Deterministic auto-resolver for Turbo Subject Focus detail levels."""

from __future__ import annotations

import math
from typing import Any, Mapping

ENGINE_SUBJECT_MIN = 0.50
ENGINE_SUBJECT_MAX = 4.00
ENGINE_BG_MIN = 0.20
ENGINE_BG_MAX = 1.50

AUTO_SUBJECT_MIN = 1.00
AUTO_SUBJECT_MAX = 3.50
AUTO_BG_MIN = 0.20
AUTO_BG_MAX = 1.00


def _clamp(value: float, low: float, high: float) -> float:
    return max(low, min(high, value))


def _parse_float(raw: Any, default: float) -> float:
    if raw is None or isinstance(raw, bool):
        return default
    try:
        val = float(str(raw).strip())
    except (TypeError, ValueError):
        return default
    return val if math.isfinite(val) else default


def _parse_int(raw: Any, default: int) -> int:
    if raw is None or isinstance(raw, bool):
        return default
    try:
        return int(round(float(str(raw).strip())))
    except (TypeError, ValueError):
        return default


def compute_auto_subject_detail(
    settings: Mapping[str, Any] | None,
    mask_coverage: float | None = None,
) -> dict[str, float]:
    """Compute balanced (subject_detail, bg_detail) weights from active settings.

    Reacts to changes in ``stopAt``, ``perceptualWeight``, ``maxResolution``,
    ``batchK``, and optional ``mask_coverage`` (fraction of opaque pixels
    belonging to the detected subject in ``0.0..1.0``).
    """
    cfg = settings or {}
    stop_at = _clamp(_parse_float(cfg.get("stopAt"), 1800.0), 64.0, 3000.0)
    perceptual_weight = _clamp(_parse_float(cfg.get("perceptualWeight"), 0.45), 0.0, 2.0)
    max_resolution = _parse_int(cfg.get("maxResolution"), 1800)
    batch_k = _parse_int(cfg.get("batchK"), 0)

    layer_t = _clamp((stop_at - 800.0) / (2950.0 - 800.0), 0.0, 1.0)
    bg = 0.44 + 0.34 * layer_t

    pw_factor = _clamp(perceptual_weight / 0.40, 0.0, 1.0)
    fg = (1.90 - 0.25 * layer_t) * (1.0 - pw_factor) + (2.15 - 0.50 * layer_t) * pw_factor

    if max_resolution >= 2400:
        fg += 0.05
    if batch_k == 1:
        fg += 0.05

    if mask_coverage is not None and isinstance(mask_coverage, (int, float)):
        cov_raw = float(mask_coverage)
        if math.isfinite(cov_raw) and 0.0 < cov_raw < 1.0:
            cov = _clamp(cov_raw, 0.01, 0.99)
            if cov < 0.15:
                scale = (0.15 - cov) / 0.15
                fg += 0.30 * scale
                bg += 0.08 * scale
            elif cov > 0.70:
                scale = (cov - 0.70) / 0.30
                fg -= 0.25 * scale

    fg_out = round(_clamp(fg, AUTO_SUBJECT_MIN, AUTO_SUBJECT_MAX), 2)
    bg_out = round(_clamp(bg, AUTO_BG_MIN, AUTO_BG_MAX), 2)
    return {
        "subject_detail": fg_out,
        "bg_detail": bg_out,
        "ratio": round(fg_out / max(0.01, bg_out), 2),
    }


def resolve_subject_detail_values(
    subject_focus: Mapping[str, Any] | None,
    settings: Mapping[str, Any] | None,
    mask_coverage: float | None = None,
) -> dict[str, Any]:
    """Resolve effective Subject Focus parameters for Auto or Manual mode.

    In ``manual`` mode, user-supplied ``subject_detail`` / ``bg_detail`` are
    preserved verbatim (clamped to engine limits) regardless of ``settings`` or
    ``mask_coverage``. In ``auto`` mode, values are derived dynamically from
    ``settings`` and ``mask_coverage``.
    """
    sf = dict(subject_focus or {})
    enabled = bool(sf.get("enabled"))
    raw_mode = str(sf.get("mode") or "auto").strip().lower()
    mode = "manual" if raw_mode == "manual" else "auto"

    if mode == "manual":
        raw_fg = sf.get("subject_detail", sf.get("subjectDetail"))
        raw_bg = sf.get("bg_detail", sf.get("bgDetail"))
        fg = round(_clamp(_parse_float(raw_fg, 2.00), ENGINE_SUBJECT_MIN, ENGINE_SUBJECT_MAX), 2)
        bg = round(_clamp(_parse_float(raw_bg, 0.55), ENGINE_BG_MIN, ENGINE_BG_MAX), 2)
        return {
            "enabled": enabled,
            "mode": mode,
            "subject_detail": fg,
            "bg_detail": bg,
            "ratio": round(fg / max(0.01, bg), 2),
        }

    auto = compute_auto_subject_detail(settings, mask_coverage=mask_coverage)
    return {
        "enabled": enabled,
        "mode": mode,
        "subject_detail": auto["subject_detail"],
        "bg_detail": auto["bg_detail"],
        "ratio": auto["ratio"],
    }
