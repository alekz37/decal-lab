from __future__ import annotations

import base64
import io
from pathlib import Path

import pytest
from PIL import Image

from ui_bridge import draw_mixin
from ui_bridge.draw_mixin import DrawMixin, decode_png_data_url


def _sample_png_data_url(width: int = 32, height: int = 32) -> str:
    img = Image.new("RGBA", (width, height), (10, 132, 255, 255))
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    return f"data:image/png;base64,{b64}"


class _DummyController(DrawMixin):
    def __init__(self) -> None:
        self.logs: list[str] = []
        self.emitted: list[tuple[str, dict]] = []
        self.added_paths: list[str] = []

    def _log_line(self, msg: str) -> None:
        self.logs.append(msg)

    def _emit(self, name: str, payload: dict) -> None:
        self.emitted.append((name, payload))

    def add_image_paths(self, paths: list[str]) -> dict:
        self.added_paths.extend(paths)
        return {
            "images": [{"path": p, "name": Path(p).name} for p in self.added_paths],
            "json_files": [],
            "added": list(paths),
        }


def test_decode_png_data_url_validation() -> None:
    with pytest.raises(ValueError):
        decode_png_data_url("data:image/jpeg;base64,AAAA")
    with pytest.raises(ValueError):
        decode_png_data_url("data:image/png;base64,bm90LXBuZw==")

    raw = decode_png_data_url(_sample_png_data_url())
    assert raw.startswith(b"\x89PNG\r\n\x1a\n")


def test_save_drawing_png_and_queue_integration(tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setattr(draw_mixin, "DRAWINGS_DIR", tmp_path / "drawings")
    ctrl = _DummyController()

    res = ctrl.save_drawing_png(_sample_png_data_url(40, 20), filename="my_livery", add_to_generate=True)
    assert res["ok"] is True
    out = Path(res["path"])
    assert out.exists()
    assert out.name == "my_livery.png"
    assert str(out) in ctrl.added_paths
    assert ctrl.emitted and ctrl.emitted[0][0] == "images_updated"
    with Image.open(out) as saved:
        assert saved.size == (40, 20)
