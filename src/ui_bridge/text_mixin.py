"""Text Vinyl Studio mixin for LiquidGlassController."""

from __future__ import annotations

import base64
import io
import json
import os
from pathlib import Path
import re
import threading
from typing import Any

from PIL import Image, ImageDraw, ImageFont

from asset_workspace import TEXT_VINYL_WORKSPACE_ROOT, text_vinyl_workspace, write_manifest, workspace_source_file
from forza_colors import describe_color, hex_to_rgb
from i18n import tr
from shared_color_palette import SharedColorPalette, get_last_color
from text.benchmark_probes import random_benchmark_text
from text.char_libraries import (
    LIBRARY_IDS,
    PAGE_SIZE,
    filtered_char_count,
    library_total,
    paginate_library,
)
from text.fonts import (
    SCRIPT_CHINESE,
    SCRIPT_JAPANESE,
    SCRIPT_KOREAN,
    SCRIPT_UNIVERSAL,
    TEXT_SCRIPT_IDS,
    coverage_message_key,
    default_fonts_for_script,
    discover_fonts_for_script_cached,
    find_font_for_text,
    format_missing_chars,
    open_system_font_settings,
    recommend_font_for_text,
    validate_text_coverage,
)
from text.geometry import (
    TEXT_SHAPE_MODE_UI_CHOICES,
    TEXT_TRACE_METHOD_UI_CHOICES,
    TRACE_METHOD_GRID,
    build_typecode_from_text_image,
    build_typecode_from_text_with_options,
    coerce_text_shape_mode_for_ui,
    estimate_typed_text_layers,
    normalize_text_trace_method,
    normalize_trace_cell_size,
    write_text_design_json,
)
from text.layer_masks import TextMaskOptions, summarize_payload_layers
from text.layout import WRITING_MODE_HORIZONTAL_LTR
from text.mandarin_chars import text_contains_hangul
from text.presets import DEFAULT_MAX_DRAWABLE_LAYERS, UI_PRESET_ORDER, get_preset


def _serialize_font(font) -> dict[str, Any]:
    return {
        "label": font.label,
        "display_name": font.display_name,
        "path": str(font.path),
        "tags": list(font.script_tags),
        "score": int(font.score),
    }


def _serialize_color(rgba: tuple[int, int, int, int]) -> dict[str, Any]:
    r, g, b, a = [max(0, min(255, int(c))) for c in rgba]
    fmt = describe_color(r, g, b)
    return {
        "r": r,
        "g": g,
        "b": b,
        "a": a,
        "hex": fmt.hex,
        "hsl": [round(fmt.hsl_h, 1), round(fmt.hsl_s, 1), round(fmt.hsl_l, 1)],
        "hsb": [round(fmt.hsb_h, 1), round(fmt.hsb_s, 1), round(fmt.hsb_b, 1)],
        "forza": [round(fmt.forza_h, 3), round(fmt.forza_s, 3), round(fmt.forza_b, 3)],
    }


class TextVinylMixin:
    """Handles fonts, glyph coverage, layer estimation, color swatches, and text/trace JSON generation."""

    def _init_text_state(self) -> None:
        self._text_lock = threading.Lock()
        self._text_running = False
        self.text_json_files: list[Path] = []
        self.text_reference_image: Path | None = None
        self.shared_palette = SharedColorPalette()
        self._text_fonts_cache: dict[str, list[dict[str, Any]]] = {}
        self._text_fonts_deep_scanned: set[str] = set()

    def text_get_bootstrap(self) -> dict[str, Any]:
        presets = []
        for pid in UI_PRESET_ORDER:
            p = get_preset(pid)
            presets.append(
                {
                    "id": p.id,
                    "label_key": p.label_key,
                    "shape_mode": p.shape_mode,
                    "cell_size": p.cell_size,
                    "fit_layer_budget": p.fit_layer_budget,
                    "extra_shapes": p.extra_shapes,
                    "max_drawable_layers": p.max_drawable_layers or DEFAULT_MAX_DRAWABLE_LAYERS,
                }
            )

        fonts_by_script: dict[str, list[dict[str, Any]]] = {}
        for script in TEXT_SCRIPT_IDS:
            fonts = [_serialize_font(f) for f in default_fonts_for_script(script)]
            self._text_fonts_cache[script] = fonts
            fonts_by_script[script] = fonts

        saved = [list(c) for c in self.shared_palette.saved_colors()]
        last = get_last_color() or (self.shared_palette.saved_colors()[0] if saved else (255, 255, 255, 255))

        with self._text_lock:
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.text_json_files]
        return {
            "scripts": [
                {"id": SCRIPT_UNIVERSAL, "label_key": "text_script_universal", "hint_key": "text_script_hint_universal"},
                {"id": SCRIPT_JAPANESE, "label_key": "text_script_japanese", "hint_key": "text_script_hint_japanese"},
                {"id": SCRIPT_KOREAN, "label_key": "text_script_korean", "hint_key": "text_script_hint_korean"},
                {"id": SCRIPT_CHINESE, "label_key": "text_script_chinese", "hint_key": "text_script_hint_chinese"},
            ],
            "presets": presets,
            "trace_methods": [
                {"id": m, "label_key": f"text_trace_method_{m}"} for m in TEXT_TRACE_METHOD_UI_CHOICES
            ],
            "shape_modes": [
                {"id": s, "label_key": f"text_shape_{s}"} for s in TEXT_SHAPE_MODE_UI_CHOICES
            ],
            "default_max_drawable_layers": DEFAULT_MAX_DRAWABLE_LAYERS,
            "fonts_by_script": fonts_by_script,
            "char_libraries": list(LIBRARY_IDS),
            "saved_colors": [_serialize_color(tuple(c)) for c in saved],
            "last_color": _serialize_color(last),
            "json_files": json_files_payload,
        }

    def text_discover_fonts(self, script: str, deep_scan: bool = False) -> dict[str, Any]:
        target_script = script if script in TEXT_SCRIPT_IDS else SCRIPT_UNIVERSAL
        if not deep_scan:
            if target_script not in self._text_fonts_cache:
                self._text_fonts_cache[target_script] = [
                    _serialize_font(f) for f in default_fonts_for_script(target_script)
                ]
            return {
                "ok": True,
                "script": target_script,
                "fonts": self._text_fonts_cache[target_script],
                "deep_scanned": target_script in self._text_fonts_deep_scanned,
            }

        def _worker():
            try:
                discovered = discover_fonts_for_script_cached(target_script, deep_scan=True)
                serialized = [_serialize_font(f) for f in discovered]
                self._text_fonts_cache[target_script] = serialized
                self._text_fonts_deep_scanned.add(target_script)
                self._emit(
                    "text_fonts_ready",
                    {
                        "ok": True,
                        "script": target_script,
                        "fonts": serialized,
                        "deep_scanned": True,
                    },
                )
            except Exception as exc:
                self._emit(
                    "text_fonts_ready",
                    {"ok": False, "script": target_script, "error": str(exc)},
                )

        threading.Thread(target=_worker, daemon=True).start()
        return {"ok": True, "scanning": True, "script": target_script}

    def text_browse_font(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            False,
            ("Fonts (*.ttf;*.otf;*.ttc)", "All files (*.*)"),
        )
        if not paths:
            return {"ok": False, "cancelled": True}
        path = Path(paths[0])
        if not path.is_file():
            return {"ok": False, "error": "Font file not found."}
        return {"ok": True, "path": str(path), "label": f"{path.stem} [CUSTOM]"}

    def text_open_font_settings(self) -> dict[str, Any]:
        open_system_font_settings()
        return {"ok": True}

    def _resolve_text_font_path(self, script: str, font_path_str: str | None) -> Path | None:
        if font_path_str:
            candidate = Path(font_path_str)
            if candidate.is_file():
                return candidate
        cached = self._text_fonts_cache.get(script) or []
        for entry in cached:
            candidate = Path(entry["path"])
            if candidate.is_file():
                return candidate
        defaults = default_fonts_for_script(script)
        if defaults:
            return defaults[0].path
        try:
            return find_font_for_text("A")
        except Exception:
            return None

    def text_check_coverage(
        self,
        text: str,
        font_path: str = "",
        script: str = SCRIPT_UNIVERSAL,
    ) -> dict[str, Any]:
        stripped = (text or "").strip()
        if not stripped:
            return {"ok": True, "empty": True, "message": "", "tone": "muted"}
        resolved = self._resolve_text_font_path(script, font_path)
        if resolved is None or not resolved.is_file():
            return {"ok": False, "message": "No font file found.", "tone": "error"}

        try:
            ok, missing = validate_text_coverage(stripped, resolved)
        except Exception as exc:
            return {"ok": False, "message": str(exc), "tone": "error"}

        discovered = discover_fonts_for_script_cached(script, deep_scan=False)
        recommendation = None
        if not ok:
            recommendation = recommend_font_for_text(stripped, script=script, fonts=discovered)
        elif text_contains_hangul(stripped) and "malgun" not in resolved.name.lower() and "kr" not in resolved.name.lower():
            recommendation = recommend_font_for_text(stripped, script=script, fonts=discovered)

        if ok:
            msg = tr(self.lang, coverage_message_key(stripped, True, missing))
            tone = "success"
            if recommendation is not None and recommendation.label and text_contains_hangul(stripped):
                msg = tr(self.lang, "text_coverage_suggest_kr").format(font=recommendation.label)
                tone = "hint"
            return {
                "ok": True,
                "message": msg,
                "tone": tone,
                "recommended_path": str(recommendation.font.path) if recommendation and recommendation.font else "",
                "recommended_label": recommendation.label if recommendation else "",
            }

        key = coverage_message_key(stripped, False, missing)
        msg = tr(self.lang, key).format(
            count=len(missing),
            chars=format_missing_chars(missing),
        )
        if recommendation is not None and recommendation.label:
            if recommendation.complete:
                msg = f"{msg} {tr(self.lang, 'text_coverage_suggest_font').format(font=recommendation.label)}"
            else:
                msg = tr(self.lang, "text_coverage_partial").format(
                    covered=recommendation.covered,
                    total=recommendation.total,
                    font=recommendation.label,
                    chars=format_missing_chars(missing),
                )
        return {
            "ok": False,
            "message": msg,
            "tone": "error",
            "missing": list(missing),
            "recommended_path": str(recommendation.font.path) if recommendation and recommendation.font else "",
            "recommended_label": recommendation.label if recommendation else "",
        }

    def text_render_font_preview(
        self,
        text: str,
        font_path: str = "",
        font_size: int = 48,
        color_rgba: list[int] | None = None,
        script: str = SCRIPT_UNIVERSAL,
    ) -> dict[str, Any]:
        stripped = (text or "").strip()
        if not stripped:
            return {"ok": False, "empty": True}
        resolved = self._resolve_text_font_path(script, font_path)
        if resolved is None or not resolved.is_file():
            return {"ok": False, "error": "Font not found"}
        size = max(14, min(96, int(font_size or 48)))
        r, g, b, a = (color_rgba or [255, 255, 255, 255])[:4]
        try:
            pil_font = ImageFont.truetype(str(resolved), size=size)
            sample = stripped[:120]
            dummy = Image.new("RGBA", (1, 1), (0, 0, 0, 0))
            draw = ImageDraw.Draw(dummy)
            bbox = draw.multiline_textbbox((0, 0), sample, font=pil_font, spacing=6)
            pad = 16
            w = max(64, min(1400, (bbox[2] - bbox[0]) + pad * 2))
            h = max(48, min(420, (bbox[3] - bbox[1]) + pad * 2))
            img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
            draw = ImageDraw.Draw(img)
            draw.multiline_text(
                (pad - bbox[0], pad - bbox[1]),
                sample,
                font=pil_font,
                fill=(int(r), int(g), int(b), max(40, int(a))),
                spacing=6,
            )
            buf = io.BytesIO()
            img.save(buf, format="PNG")
            data_url = "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode("ascii")
            return {"ok": True, "data_url": data_url}
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

    def _parse_text_options(self, payload: dict[str, Any]) -> dict[str, Any]:
        preset_id = str(payload.get("preset") or "").strip()
        if preset_id:
            try:
                p = get_preset(preset_id)
                base = {
                    "shape_mode": p.shape_mode,
                    "cell_size": p.cell_size,
                    "fit_layer_budget": p.fit_layer_budget,
                    "extra_shapes": p.extra_shapes,
                    "max_drawable_layers": p.max_drawable_layers or DEFAULT_MAX_DRAWABLE_LAYERS,
                }
                payload = {**base, **{k: v for k, v in payload.items() if v not in (None, "")}}
            except Exception:
                pass
        try:
            max_layers = int(payload.get("max_drawable_layers") or DEFAULT_MAX_DRAWABLE_LAYERS)
        except (TypeError, ValueError):
            max_layers = DEFAULT_MAX_DRAWABLE_LAYERS
        max_layers = max(1, min(max_layers, 2996))
        try:
            font_size = max(16, min(400, int(payload.get("font_size") or 120)))
        except (TypeError, ValueError):
            font_size = 120
        cell_size = normalize_trace_cell_size(payload.get("cell_size") or 1)
        shape_mode = coerce_text_shape_mode_for_ui(payload.get("shape_mode"))
        trace_method = normalize_text_trace_method(payload.get("trace_method") or TRACE_METHOD_GRID)
        extra_shapes = bool(payload.get("extra_shapes", False))
        fit_budget = bool(payload.get("fit_layer_budget", False))
        mask_options = TextMaskOptions(
            include_boundary_masks=bool(payload.get("include_boundary_masks", False)),
            include_polish_masks=bool(payload.get("include_polish_masks", False)),
            max_drawable_layers=max_layers,
        )
        return {
            "font_size": font_size,
            "cell_size": cell_size,
            "shape_mode": shape_mode,
            "trace_method": trace_method,
            "use_forza_font": False,
            "forza_font_index": 1,
            "fit_layer_budget": fit_budget,
            "max_drawable_layers": max_layers,
            "extra_shapes": extra_shapes,
            "mask_options": mask_options,
            "writing_mode": WRITING_MODE_HORIZONTAL_LTR,
        }

    def text_estimate_layers(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        text = str(payload.get("text") or "").strip()
        if not text:
            return {"ok": True, "empty": True, "message": tr(self.lang, "text_layer_estimate_idle")}

        script = str(payload.get("script") or SCRIPT_UNIVERSAL)
        font_path = self._resolve_text_font_path(script, payload.get("font_path"))
        options = self._parse_text_options(payload)
        try:
            layers, cell_used, summary = estimate_typed_text_layers(
                text,
                font_path=font_path,
                font_size=options["font_size"],
                cell_size=options["cell_size"],
                shape_mode=options["shape_mode"],
                use_forza_font=False,
                forza_font_index=1,
                fit_layer_budget=options["fit_layer_budget"],
                max_drawable_layers=options["max_drawable_layers"],
                extra_shapes=options["extra_shapes"],
                trace_method=options["trace_method"],
                mask_options=options["mask_options"],
                writing_mode=options["writing_mode"],
            )
            drawable = int(summary.get("drawable_count", layers))
            polish = int(summary.get("polish_mask_count", 0))
            boundary = int(summary.get("boundary_mask_count", 0))
            mask_layers = polish + boundary
            cell_note = (
                tr(self.lang, "text_layer_estimate_cell").format(cell=cell_used)
                if options["fit_layer_budget"]
                else ""
            )
            mask_detail = (
                tr(self.lang, "text_layer_estimate_masks_detail").format(
                    polish=polish, boundary=boundary
                )
                if mask_layers
                else ""
            )
            if options["extra_shapes"]:
                mode_note = " " + tr(self.lang, "text_layer_estimate_extra_shapes")
            else:
                mode_note = " " + tr(self.lang, f"text_layer_estimate_{options['trace_method']}")
            message = tr(self.lang, "text_layer_estimate_ok").format(
                drawable=drawable,
                mask_layers=mask_layers,
                template=layers,
                cell_note=cell_note + mask_detail,
                mode_note=mode_note,
            )
            return {
                "ok": True,
                "total": layers,
                "drawable": drawable,
                "polish": polish,
                "boundary": boundary,
                "mask_layers": mask_layers,
                "cell_used": cell_used,
                "message": message,
            }
        except Exception as exc:
            return {
                "ok": False,
                "error": str(exc),
                "message": tr(self.lang, "text_layer_estimate_error").format(error=exc),
            }

    def text_random_benchmark(self, script: str = SCRIPT_UNIVERSAL) -> dict[str, Any]:
        target = script if script in TEXT_SCRIPT_IDS else SCRIPT_UNIVERSAL
        return {"text": random_benchmark_text(target)}

    def text_get_char_library(
        self,
        library_id: str,
        page: int = 0,
        query: str = "",
    ) -> dict[str, Any]:
        if library_id not in LIBRARY_IDS:
            return {"ok": False, "error": f"Unknown library: {library_id}"}
        chars, actual_page, total_pages = paginate_library(library_id, int(page or 0), query or "", page_size=PAGE_SIZE)
        total_count = filtered_char_count(library_id, query or "") if query else library_total(library_id)
        return {
            "ok": True,
            "library_id": library_id,
            "chars": chars,
            "page": actual_page,
            "total_pages": total_pages,
            "total_count": total_count,
        }

    def text_save_color(self, r: int, g: int, b: int, a: int = 255) -> dict[str, Any]:
        rgba = self.shared_palette.push(r, g, b, a, notify=False, persist=True)
        return {
            "ok": True,
            "color": _serialize_color(rgba),
            "saved_colors": [_serialize_color(c) for c in self.shared_palette.saved_colors()],
        }

    def text_describe_hex(self, hex_value: str, a: int = 255) -> dict[str, Any]:
        rgb = hex_to_rgb(hex_value)
        if rgb is None:
            return {"ok": False, "error": tr(self.lang, "text_color_invalid")}
        return {"ok": True, "color": _serialize_color((rgb.r, rgb.g, rgb.b, a))}

    def text_pick_reference_image(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            False,
            ("Images (*.png;*.jpg;*.jpeg;*.bmp;*.webp)", "All files (*.*)"),
        )
        if not paths:
            return {"ok": False, "cancelled": True}
        path = Path(paths[0])
        if not path.is_file():
            return {"ok": False, "error": "Image not found."}
        self.text_reference_image = path
        prev = self.get_preview("image", str(path), force_refresh=True)
        return {
            "ok": True,
            "path": str(path),
            "name": path.name,
            "data_url": prev.get("data_url", ""),
        }

    @staticmethod
    def _text_output_path(stem: str, *, mode: str = "typed", identity: str | None = None) -> Path:
        safe = re.sub(r"[^\w\u3040-\u30ff\u3400-\u9fff-]+", "_", stem, flags=re.UNICODE).strip("_")
        if not safe:
            safe = "text_vinyl"
        identity = identity or stem or safe
        paths = text_vinyl_workspace(mode, identity).ensure()
        return paths.json_finals / f"{safe[:48]}.json"

    def _finish_text_json(
        self,
        payload: dict[str, Any],
        output: Path,
        shape_mode: str,
        cell_used: int,
    ) -> None:
        write_text_design_json(output, payload)
        summary = summarize_payload_layers(payload)
        layers = int(summary["total_layers"])
        mask_note = ""
        if summary.get("polish_mask_count") or summary.get("boundary_mask_count"):
            mask_note = tr(self.lang, "text_done_masks").format(
                polish=summary.get("polish_mask_count", 0),
                boundary=summary.get("boundary_mask_count", 0),
            )
        try:
            from datetime import datetime, timezone

            root = output.parent.parent
            if root.parent == TEXT_VINYL_WORKSPACE_ROOT:
                manifest_path = root / "manifest.json"
                body: dict[str, Any] = {}
                if manifest_path.is_file():
                    body = json.loads(manifest_path.read_text(encoding="utf-8"))
                body.setdefault("workspace_id", root.name)
                body.setdefault("kind", "text_vinyl")
                body.update(
                    {
                        "label": output.name,
                        "layers": layers,
                        "shape_mode": shape_mode,
                        "output": str(output),
                        "updated_at": datetime.now(timezone.utc).isoformat(),
                    }
                )
                manifest_path.write_text(json.dumps(body, indent=2) + "\n", encoding="utf-8")
        except Exception:
            pass

        with self._text_lock:
            if output not in self.text_json_files:
                self.text_json_files.append(output)
            text_json_payload = [{"path": str(p), "name": p.name} for p in self.text_json_files]
        preview = self.get_preview("json", str(output), force_refresh=True)
        self._log_line(tr(self.lang, "text_done").format(layers=layers, mask_note=mask_note, path=output))
        self._log_line(tr(self.lang, "text_template_hint"))
        self._emit(
            "text_json_done",
            {
                "ok": True,
                "path": str(output),
                "name": output.name,
                "cell_used": cell_used,
                "summary": summary,
                "preview_data_url": preview.get("data_url", ""),
                "json_files": text_json_payload,
            },
        )
        self._emit("status", {"state": "done", "label": tr(self.lang, "done")})

    def _parse_color_tuple(self, payload: dict[str, Any]) -> tuple[int, int, int, int]:
        raw = payload.get("color") or [255, 255, 255, 255]
        if isinstance(raw, dict):
            return (
                max(0, min(255, int(raw.get("r", 255)))),
                max(0, min(255, int(raw.get("g", 255)))),
                max(0, min(255, int(raw.get("b", 255)))),
                max(0, min(255, int(raw.get("a", 255)))),
            )
        return (
            max(0, min(255, int(raw[0]))),
            max(0, min(255, int(raw[1]))),
            max(0, min(255, int(raw[2]))),
            max(0, min(255, int(raw[3] if len(raw) > 3 else 255))),
        )

    def text_generate_typed(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        text = str(payload.get("text") or "").strip()
        if not text:
            msg = tr(self.lang, "text_log_enter_text")
            self._log_line(msg)
            return {"ok": False, "error": msg}

        script = str(payload.get("script") or SCRIPT_UNIVERSAL)
        font_path = self._resolve_text_font_path(script, payload.get("font_path"))
        if font_path is None:
            msg = f"{tr(self.lang, 'text_failed')}: No font resolved."
            self._log_line(msg)
            return {"ok": False, "error": msg}

        with self._text_lock:
            if self._text_running:
                return {"ok": False, "error": "Text Vinyl generation is already running."}
            self._text_running = True

        color = self._parse_color_tuple(payload)
        options = self._parse_text_options(payload)
        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})
        self._log_line(tr(self.lang, "text_generating"))

        def _worker():
            try:
                result_payload, cell_used = build_typecode_from_text_with_options(
                    text,
                    color=color,
                    font_path=font_path,
                    font_size=options["font_size"],
                    cell_size=options["cell_size"],
                    shape_mode=options["shape_mode"],
                    use_forza_font=False,
                    forza_font_index=1,
                    fit_layer_budget=options["fit_layer_budget"],
                    max_drawable_layers=options["max_drawable_layers"],
                    extra_shapes=options["extra_shapes"],
                    trace_method=options["trace_method"],
                    mask_options=options["mask_options"],
                    writing_mode=options["writing_mode"],
                )
                if cell_used != options["cell_size"]:
                    self._log_line(
                        tr(self.lang, "text_log_cell_size_adjusted").format(cell=cell_used)
                    )
                paths = text_vinyl_workspace("typed", text).ensure()
                write_manifest(
                    paths,
                    {
                        "label": text[:48],
                        "mode": "typed",
                        "source_original": text[:120],
                    },
                )
                output = self._text_output_path(text[:12], mode="typed", identity=text)
                self._finish_text_json(result_payload, output, options["shape_mode"], cell_used)
            except Exception as exc:
                self._log_line(f"{tr(self.lang, 'text_failed')}: {exc}")
                self._emit("text_json_done", {"ok": False, "error": str(exc)})
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
            finally:
                with self._text_lock:
                    self._text_running = False

        threading.Thread(target=_worker, daemon=True).start()
        return {"ok": True}

    def text_generate_trace(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        raw_path = str(payload.get("image_path") or (self.text_reference_image or "")).strip()
        if not raw_path or not Path(raw_path).is_file():
            msg = tr(self.lang, "text_log_choose_trace_image")
            self._log_line(msg)
            return {"ok": False, "error": msg}

        with self._text_lock:
            if self._text_running:
                return {"ok": False, "error": "Text Vinyl generation is already running."}
            self._text_running = True

        source = Path(raw_path)
        color = self._parse_color_tuple(payload)
        invert = bool(payload.get("invert", False))
        options = self._parse_text_options(payload)
        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})
        self._log_line(tr(self.lang, "text_generating"))

        def _worker():
            try:
                identity = str(source.resolve())
                paths = text_vinyl_workspace("trace", identity).ensure()
                trace_input = source
                try:
                    from file_management_settings import load_file_management_settings

                    if load_file_management_settings().effective_copy_trace_references():
                        import shutil

                        destination = workspace_source_file(paths, source.suffix or ".png")
                        if not destination.exists() or source.stat().st_mtime > destination.stat().st_mtime:
                            shutil.copy2(source, destination)
                        trace_input = destination
                except Exception:
                    pass

                result_payload = build_typecode_from_text_image(
                    trace_input,
                    color=color,
                    cell_size=options["cell_size"],
                    invert=invert,
                    shape_mode=options["shape_mode"],
                    extra_shapes=options["extra_shapes"],
                    trace_method=options["trace_method"],
                    mask_options=options["mask_options"],
                )
                output = self._text_output_path(source.stem, mode="trace", identity=identity)
                write_manifest(
                    paths,
                    {
                        "label": source.name,
                        "mode": "trace",
                        "source_original": identity,
                        "shape_mode": options["shape_mode"],
                    },
                )
                self._finish_text_json(
                    result_payload, output, options["shape_mode"], options["cell_size"]
                )
            except Exception as exc:
                self._log_line(f"{tr(self.lang, 'text_failed')}: {exc}")
                self._emit("text_json_done", {"ok": False, "error": str(exc)})
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
            finally:
                with self._text_lock:
                    self._text_running = False

        threading.Thread(target=_worker, daemon=True).start()
        return {"ok": True}

    def text_add_json(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            True,
            ("Geometry JSON (*.json)", "All files (*.*)"),
        )
        added: list[str] = []
        with self._text_lock:
            for raw in paths:
                p = Path(raw)
                if p.is_file() and p.suffix.lower() == ".json" and p not in self.text_json_files:
                    self.text_json_files.append(p)
                    added.append(str(p))
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.text_json_files]
        return {
            "json_files": json_files_payload,
            "added": added,
        }

    def text_remove_json(self, path_str: str) -> dict[str, Any]:
        target = Path(path_str)
        with self._text_lock:
            self.text_json_files = [p for p in self.text_json_files if p != target]
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.text_json_files]
        return {"json_files": json_files_payload}

    def text_send_to_import(self, paths: list[str] | None = None) -> dict[str, Any]:
        targets = [Path(p) for p in (paths or []) if Path(p).is_file()]
        if not targets:
            with self._text_lock:
                candidates = list(self.text_json_files)
            targets = [p for p in candidates if p.is_file()]
        if not targets:
            msg = tr(self.lang, "text_log_no_json_to_send")
            self._log_line(msg)
            return {"ok": False, "error": msg}

        added = 0
        with self.outputs_lock:
            for p in targets:
                if p not in self.json_files:
                    self.json_files.append(p)
                    added += 1
            json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
        if added:
            self._log_line(tr(self.lang, "text_log_added_json_import").format(count=added))
        else:
            self._log_line(tr(self.lang, "text_log_json_already_import"))

        payload = {
            "json_files": json_files_payload,
            "added": [str(p) for p in targets],
        }
        self._emit("json_files_updated", payload)
        return {"ok": True, "added_count": added, **payload}

    def text_open_output_folder(self) -> dict[str, Any]:
        TEXT_VINYL_WORKSPACE_ROOT.mkdir(parents=True, exist_ok=True)
        os.startfile(TEXT_VINYL_WORKSPACE_ROOT)
        return {"ok": True, "path": str(TEXT_VINYL_WORKSPACE_ROOT)}

    def text_layer_stack_summary(self, path_str: str) -> dict[str, Any]:
        path = Path(path_str)
        if not path.is_file():
            return {"ok": False}
        try:
            payload = json.loads(path.read_text(encoding="utf-8"))
            summary = summarize_payload_layers(payload)
            return {"ok": True, "summary": summary}
        except Exception as exc:
            return {"ok": False, "error": str(exc)}
