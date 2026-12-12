"""Draw Studio mixin for saving canvas drawings and loading tracing references."""

from __future__ import annotations

import base64
from datetime import datetime
from pathlib import Path
import re
from typing import Any

from app_paths import DATA_ROOT

DRAWINGS_DIR = DATA_ROOT / "runtime" / "drawings"
_PNG_SIG = b"\x89PNG\r\n\x1a\n"
_SAFE_FILENAME_RE = re.compile(r"[^A-Za-z0-9_.-]+")


def _sanitize_png_filename(filename: str | None) -> str:
    raw = str(filename or "").strip()
    if not raw:
        stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
        return f"drawing_{stamp}.png"
    stem = _SAFE_FILENAME_RE.sub("_", Path(raw).stem).strip("._") or "drawing"
    return f"{stem[:64]}.png"


def _unique_path(directory: Path, filename: str) -> Path:
    directory.mkdir(parents=True, exist_ok=True)
    candidate = directory / filename
    if not candidate.exists():
        return candidate
    stem = candidate.stem
    ext = candidate.suffix or ".png"
    counter = 2
    while candidate.exists():
        candidate = directory / f"{stem}_{counter}{ext}"
        counter += 1
    return candidate


def decode_png_data_url(data_url: str) -> bytes:
    raw = str(data_url or "").strip()
    prefix = "data:image/png;base64,"
    if not raw.startswith(prefix):
        raise ValueError("Expected a PNG data URL (data:image/png;base64,...)")
    b64_part = raw[len(prefix) :]
    if not b64_part:
        raise ValueError("Empty PNG payload")
    png_bytes = base64.b64decode(b64_part, validate=True)
    if not png_bytes.startswith(_PNG_SIG):
        raise ValueError("Invalid PNG image signature")
    return png_bytes


class DrawMixin:
    """Controller mixin providing Draw Studio PNG export & reference loading."""

    def save_drawing_png(
        self,
        data_url: str,
        filename: str = "",
        add_to_generate: bool = False,
        ask_path: bool = False,
    ) -> dict[str, Any]:
        try:
            png_bytes = decode_png_data_url(data_url)
        except Exception as exc:
            return {"ok": False, "error": str(exc)}

        safe_name = _sanitize_png_filename(filename)
        if ask_path:
            DRAWINGS_DIR.mkdir(parents=True, exist_ok=True)
            chosen = self._file_dialog_save(
                str(DRAWINGS_DIR),
                safe_name,
                ("PNG Image (*.png)",),
            )
            if not chosen:
                return {"ok": False, "cancelled": True}
            out_path = Path(chosen)
            if out_path.suffix.lower() != ".png":
                out_path = out_path.with_suffix(".png")
            out_path.parent.mkdir(parents=True, exist_ok=True)
        else:
            out_path = _unique_path(DRAWINGS_DIR, safe_name)

        out_path.write_bytes(png_bytes)
        self._log_line(f"Saved drawing: {out_path.name}")

        result: dict[str, Any] = {
            "ok": True,
            "path": str(out_path),
            "name": out_path.name,
        }
        if add_to_generate:
            added_res = self.add_image_paths([str(out_path)])
            if str(out_path) not in added_res.get("added", []):
                added_res["added"] = [str(out_path)]
            self._emit("images_updated", added_res)
            result.update(added_res)
        return result

    def pick_draw_reference_image(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            False,
            ("Images (*.png;*.jpg;*.jpeg;*.bmp)", "All files (*.*)"),
        )
        if not paths:
            return {"ok": False, "cancelled": True}
        path = Path(paths[0])
        if not path.exists() or not path.is_file():
            return {"ok": False, "error": "File not found"}
        encoded = self._encode_highres_image_rgba(path, max_dim=2048)
        if not encoded:
            return {"ok": False, "error": "Could not load image"}
        data_url, w, h = encoded
        return {
            "ok": True,
            "path": str(path),
            "name": path.name,
            "data_url": data_url,
            "width": w,
            "height": h,
        }
