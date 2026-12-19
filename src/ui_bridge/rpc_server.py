"""Thin JSON-RPC stdio bridge for the native Rust (egui/eframe) UI.

Reads line-delimited JSON requests from stdin:
    {"id": 1, "method": "get_initial_state", "args": []}

Writes line-delimited JSON responses and asynchronous events to stdout:
    {"type": "response", "id": 1, "ok": true, "result": ...}
    {"type": "event", "event": "log", "payload": {"line": "..."}}
"""

from __future__ import annotations

import json
import queue
import sys
import threading
from pathlib import Path
from typing import Any

# --- Protect the JSON channel -------------------------------------------------
# Keep a private UTF-8 handle to the real stdout/stdin, then point sys.stdout at
# stderr so that stray print() calls from imported modules can never corrupt the
# line-delimited JSON stream.
_REAL_STDOUT = open(  # noqa: SIM115 - lives for the whole process
    sys.stdout.fileno(), mode="w", encoding="utf-8", errors="replace", newline="\n", closefd=False
)
_REAL_STDIN = open(  # noqa: SIM115
    sys.stdin.fileno(), mode="r", encoding="utf-8", errors="replace", closefd=False
)
sys.stdout = sys.stderr

# Ensure src/ is importable when launched directly as a script.
SRC_DIR = Path(__file__).resolve().parents[1]
if str(SRC_DIR) not in sys.path:
    sys.path.insert(0, str(SRC_DIR))

from ui_bridge.controller import LiquidGlassController  # noqa: E402

# Methods that must run immediately, even while a long call is in flight.
_INTERRUPT_METHODS = {"stop_generate", "region_stop", "shutdown"}


class _StdoutWriter:
    def __init__(self) -> None:
        self._lock = threading.Lock()

    def write_obj(self, obj: dict[str, Any]) -> None:
        line = json.dumps(obj, ensure_ascii=False, default=str)
        with self._lock:
            try:
                _REAL_STDOUT.write(line + "\n")
                _REAL_STDOUT.flush()
            except (OSError, ValueError):
                pass


class _RpcWindowShim:
    """Minimal shim mimicking pywebview's window surface used by LiquidGlassController."""

    def __init__(self, emit_fn) -> None:
        self._emit_fn = emit_fn
        self.width = 1280
        self.height = 800
        self.x = 0
        self.y = 0

    def evaluate_js(self, _script: str) -> None:
        return None

    def toggle_fullscreen(self) -> None:
        return None

    def create_file_dialog(self, *_args: Any, **_kwargs: Any) -> list[str]:
        # Native UI opens its own (rfd) dialogs and passes explicit paths.
        return []


def main() -> int:
    writer = _StdoutWriter()
    initial_images = [arg for arg in sys.argv[1:] if arg and not arg.startswith("-")]
    controller = LiquidGlassController(initial_images)

    def _emit_override(event_name: str, payload: Any) -> None:
        if controller.closed:
            return
        writer.write_obj({"type": "event", "event": event_name, "payload": payload})

    def _file_dialog_open_override(*_args: Any, **_kwargs: Any) -> list[str]:
        return []

    def _file_dialog_save_override(*_args: Any, **_kwargs: Any) -> None:
        return None

    controller.attach_window(_RpcWindowShim(_emit_override))
    controller._emit = _emit_override  # type: ignore[method-assign]
    controller._file_dialog_open = _file_dialog_open_override  # type: ignore[method-assign]
    controller._file_dialog_save = _file_dialog_save_override  # type: ignore[method-assign]

    jobs: queue.Queue = queue.Queue()

    def _worker() -> None:
        while True:
            job = jobs.get()
            if job is None:
                return
            _call(writer, *job)

    threading.Thread(target=_worker, daemon=True).start()

    for raw_line in _REAL_STDIN:
        line = raw_line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError as exc:
            writer.write_obj({"type": "response", "id": None, "ok": False, "error": f"Invalid JSON: {exc}"})
            continue

        req_id = req.get("id")
        method_name = str(req.get("method") or "").strip()
        args = req.get("args") or []
        if not isinstance(args, list):
            args = [args]

        if method_name == "shutdown":
            try:
                controller.shutdown()
            finally:
                writer.write_obj({"type": "response", "id": req_id, "ok": True, "result": {"ok": True}})
            break

        if not method_name or method_name.startswith("_"):
            writer.write_obj({"type": "response", "id": req_id, "ok": False, "error": f"Invalid method: {method_name}"})
            continue

        method = getattr(controller, method_name, None)
        if not callable(method):
            writer.write_obj({"type": "response", "id": req_id, "ok": False, "error": f"Unknown method: {method_name}"})
            continue

        if method_name in _INTERRUPT_METHODS:
            threading.Thread(target=_call, args=(writer, req_id, method, args), daemon=True).start()
        else:
            jobs.put((req_id, method, args))

    jobs.put(None)

    if not controller.closed:
        controller.shutdown()
    return 0


def _call(writer: _StdoutWriter, req_id: Any, method: Any, args: list[Any]) -> None:
    try:
        result = method(*args)
        writer.write_obj({"type": "response", "id": req_id, "ok": True, "result": result})
    except Exception as exc:  # noqa: BLE001
        writer.write_obj({"type": "response", "id": req_id, "ok": False, "error": str(exc)})


if __name__ == "__main__":
    raise SystemExit(main())
