from __future__ import annotations

import io
import json
import os
from pathlib import Path
import queue
import sys
import threading
import types
import zipfile

import pytest
from PIL import Image

import ui_preferences
import ui_bridge.controller as controller_mod
import ui_bridge.export_mixin as export_mixin_mod
import ui_bridge.region_mixin as region_mixin_mod
import ui_bridge.webview_host as webview_host_mod
from ui_bridge.export_mixin import ExportMixin


@pytest.fixture
def isolated_prefs(tmp_path, monkeypatch):
    path = tmp_path / "settings" / "ui_preferences.json"
    monkeypatch.setattr(ui_preferences, "PREFERENCES_PATH", path)
    return path


class _StubExportController(ExportMixin):
    def __init__(self, tmp_path: Path):
        self.lang = "en"
        self.selected_pid_label = "FH6 (pid 4242)"
        self.logs: list[str] = []
        self.events: list[tuple[str, dict]] = []
        self._save_choice: str | None = None
        self._live_pid: int | None = 4242
        self._game_io_available = True
        self._init_export_state()
        self.full_shape_last_output_dir = tmp_path

    def _log_line(self, msg: str) -> None:
        self.logs.append(msg)

    def _emit(self, name: str, payload: dict) -> None:
        self.events.append((name, payload))

    def _ensure_live_game_pid(self, _game: str, _pid_text: str) -> int | None:
        return self._live_pid

    def _file_dialog_save(self, _dir: str, _default_name: str, _types) -> str | None:
        return self._save_choice

    def _acquire_game_io(self) -> bool:
        return self._game_io_available

    def _release_game_io(self) -> None:
        pass


class TestExportMixinHardening:
    def test_candidate_shape_count_and_rejection_rules(self, tmp_path):
        stub = _StubExportController(tmp_path)
        cand = {
            "valid_ptrs": 50,
            "sample_ok_count": 8,
            "vector_ok": True,
            "vector_count": 50,
            "capacity_count": 64,
            "shape_id_counts_all": {"102": 45},
        }
        assert stub._candidate_shape_count(cand, 102) == 45
        assert stub._candidate_rejection(cand, 50, True) == ""

        cand_bad_vec = dict(cand, vector_ok=False)
        assert "vector metadata" in stub._candidate_rejection(cand_bad_vec, 50, False)

        cand_bad_cnt = dict(cand, vector_count=49)
        assert "vector_count=49" in stub._candidate_rejection(cand_bad_cnt, 50, False)

        cand_bad_cap = dict(cand, capacity_count=10)
        assert "capacity_count=10" in stub._candidate_rejection(cand_bad_cap, 50, False)

        cand_bad_circle = dict(cand, shape_id_counts_all={"102": 10})
        assert "circle_template_check" in stub._candidate_rejection(cand_bad_circle, 50, True)

    def test_full_shape_run_dir_sanitizes_label(self, tmp_path, monkeypatch):
        monkeypatch.setattr(export_mixin_mod, "FULL_SHAPE_ROOT", tmp_path)
        stub = _StubExportController(tmp_path)
        run_dir = stub._full_shape_run_dir("export", "my/bad:label*name")
        assert run_dir.is_dir()
        assert run_dir.parent == tmp_path
        assert "my-bad-label-name" in run_dir.name

    def test_start_full_shape_export_guards(self, tmp_path):
        stub = _StubExportController(tmp_path)
        bad = stub.start_full_shape_export({"layer_count": "abc"})
        assert bad["ok"] is False and bad["missing_layer_count"] is True

        stub._live_pid = None
        no_game = stub.start_full_shape_export({"layer_count": "10"})
        assert no_game["ok"] is False

        stub._live_pid = 4242
        stub._save_choice = None
        cancelled = stub.start_full_shape_export({"layer_count": "10"})
        assert cancelled["ok"] is False and cancelled["cancelled"] is True

        stub._save_choice = str(tmp_path / "out.json")
        stub._game_io_available = False
        busy = stub.start_full_shape_export({"layer_count": "10"})
        assert busy["ok"] is False
        assert "already running" in busy["error"].lower()

    def test_export_full_shape_report_creates_zip(self, tmp_path):
        stub = _StubExportController(tmp_path)
        missing = stub.export_full_shape_report()
        assert missing["ok"] is False

        run_dir = tmp_path / "run1"
        run_dir.mkdir()
        (run_dir / "report.json").write_text('{"ok": true}', encoding="utf-8")
        (run_dir / "notes.txt").write_text("hello", encoding="utf-8")
        stub.full_shape_last_run_dir = run_dir

        zip_out = tmp_path / "bundle"
        stub._save_choice = str(zip_out)
        res = stub.export_full_shape_report()
        assert res["ok"] is True
        actual_zip = Path(res["path"])
        assert actual_zip.suffix == ".zip"
        assert actual_zip.is_file()
        with zipfile.ZipFile(actual_zip, "r") as zf:
            assert sorted(zf.namelist()) == ["notes.txt", "report.json"]


class TestWebviewHostHelpers:
    def test_apply_win32_dark_titlebar_noop_off_windows(self, monkeypatch):
        monkeypatch.setattr(webview_host_mod.os, "name", "posix")
        webview_host_mod._apply_win32_dark_titlebar("Forza Painter FH6")

    def test_attach_drag_drop_dispatches_images_and_jsons(self, tmp_path, monkeypatch):
        img = tmp_path / "car.png"
        js = tmp_path / "car.json"
        img.write_bytes(b"png")
        js.write_text("{}", encoding="utf-8")

        captured_handlers = []

        class _FakeDOMEventHandler:
            def __init__(self, cb, **_kw):
                self.cb = cb
                captured_handlers.append(cb)

        fake_dom_mod = types.ModuleType("webview.dom")
        fake_dom_mod.DOMEventHandler = _FakeDOMEventHandler
        monkeypatch.setitem(sys.modules, "webview.dom", fake_dom_mod)

        class _EventList:
            def __iadd__(self, _handler):
                return self

        class _FakeWindow:
            def __init__(self):
                self.dom = types.SimpleNamespace(
                    document=types.SimpleNamespace(
                        events=types.SimpleNamespace(drop=_EventList())
                    )
                )

        class _FakeController:
            def __init__(self):
                self.images_added = []
                self.jsons_added = []
                self.emitted = []

            def add_image_paths(self, paths):
                self.images_added.extend(paths)
                return {"images": paths}

            def add_json_paths(self, paths):
                self.jsons_added.extend(paths)
                return {"json_files": paths}

            def _emit(self, name, payload):
                self.emitted.append((name, payload))

        ctrl = _FakeController()
        webview_host_mod._attach_drag_drop(_FakeWindow(), ctrl)
        assert len(captured_handlers) == 1
        captured_handlers[0](
            {
                "dataTransfer": {
                    "files": [
                        {"pywebviewFullPath": str(img)},
                        {"pywebviewFullPath": str(js)},
                        {"pywebviewFullPath": str(tmp_path / "ignore.txt")},
                    ]
                }
            }
        )
        assert ctrl.images_added == [str(img)]
        assert ctrl.jsons_added == [str(js)]
        event_names = [name for name, _ in ctrl.emitted]
        assert event_names == ["images_updated", "json_files_updated", "files_dropped"]


class TestPreviewPollingAndLocks:
    def test_region_polling_handles_oserror_retries_encode_and_cleans_orphan(
        self, isolated_prefs, tmp_path, monkeypatch
    ):
        ctrl = controller_mod.LiquidGlassController()
        preview_file = tmp_path / "_exe_preview_001.png"
        Image.new("RGB", (8, 8), (255, 0, 0)).save(preview_file)

        terminated = []

        class _FakeProc:
            def __init__(self):
                self.stdout = io.StringIO("")
                self.returncode = None
                self.polls = 0

            def poll(self):
                self.polls += 1
                if self.polls <= 2:
                    return None
                self.returncode = 0
                return 0

        fake_proc = _FakeProc()
        monkeypatch.setattr(ctrl, "_popen_registered", lambda *_a, **_kw: fake_proc)
        monkeypatch.setattr(ctrl, "_terminate_process", lambda p: terminated.append(p))
        monkeypatch.setattr(region_mixin_mod, "GENERATOR_PREVIEW_SCAN_SECONDS", 0.0)
        monkeypatch.setattr(region_mixin_mod, "GENERATOR_POLL_SLEEP_SECONDS", 0.0)

        # First encode fails (returns None), second succeeds -> should retry and emit once
        encode_calls = {"n": 0}

        def _flaky_encode(_path, max_dim=1024):
            encode_calls["n"] += 1
            if encode_calls["n"] == 1:
                return None
            return ("data:image/png;base64,OK", 8, 8)

        emitted = []
        monkeypatch.setattr(region_mixin_mod, "_encode_png_data_url", _flaky_encode)
        monkeypatch.setattr(ctrl, "_emit", lambda name, payload: emitted.append((name, payload)))

        # Simulate vanishing file during glob stat by patching Path.glob
        good_file = preview_file
        vanishing_file = tmp_path / "_exe_preview_vanished.png"
        orig_glob = Path.glob

        def _fake_glob(self, pattern):
            if self == tmp_path and pattern == "_exe_preview*.png":
                return iter([vanishing_file, good_file])
            return orig_glob(self, pattern)

        monkeypatch.setattr(Path, "glob", _fake_glob)
        ok, err = ctrl._run_region_generator(["dummy"], tmp_path)
        assert ok is True and err == ""
        assert encode_calls["n"] == 2
        assert len([e for e in emitted if e[0] == "region_preview"]) == 1
        assert terminated == []

        # Now verify unexpected exception terminates orphaned proc in finally:
        class _OrphanProc:
            def __init__(self):
                self.stdout = io.StringIO("")
                self.returncode = None

            def poll(self):
                return None

        orphan = _OrphanProc()
        monkeypatch.setattr(ctrl, "_popen_registered", lambda *_a, **_kw: orphan)
        monkeypatch.setattr(Path, "glob", lambda self, pattern: (_ for _ in ()).throw(RuntimeError("boom")))
        with pytest.raises(RuntimeError, match="boom"):
            ctrl._run_region_generator(["dummy"], tmp_path)
        assert terminated == [orphan]

    def test_emit_preview_returns_bool(self, isolated_prefs, tmp_path, monkeypatch):
        ctrl = controller_mod.LiquidGlassController()
        img = tmp_path / "p.png"
        Image.new("RGB", (4, 4), (0, 255, 0)).save(img)
        emitted = []
        monkeypatch.setattr(ctrl, "_emit", lambda name, payload: emitted.append((name, payload)))

        assert ctrl._emit_preview("image", tmp_path / "missing.png", force_refresh=True) is False
        assert ctrl._emit_preview("image", img, force_refresh=True) is True
        assert len(emitted) == 1

    def test_outputs_and_json_files_concurrent_stress(self, isolated_prefs, tmp_path):
        ctrl = controller_mod.LiquidGlassController()
        files = []
        for i in range(40):
            p = tmp_path / f"shape_{i}.json"
            p.write_text('{"shapes":[]}', encoding="utf-8")
            files.append(p)

        errors: list[BaseException] = []

        def _worker(tid: int):
            try:
                for step in range(25):
                    idx = (tid * 7 + step) % len(files)
                    p = files[idx]
                    ctrl.add_json_paths([str(p)])
                    ctrl._add_json_paths([p])
                    if step % 3 == 0:
                        ctrl.use_generated_outputs()
                    if step % 4 == 0:
                        ctrl.text_send_to_import([str(p)])
                    if step % 5 == 0:
                        ctrl.remove_json(str(p))
            except BaseException as exc:
                errors.append(exc)

        threads = [threading.Thread(target=_worker, args=(i,)) for i in range(8)]
        for t in threads:
            t.start()
        for t in threads:
            t.join(timeout=10.0)
        assert errors == []

    def test_text_running_guard_rejects_overlap_and_resets_on_error(
        self, isolated_prefs, monkeypatch
    ):
        import ui_bridge.text_mixin as text_mixin_mod

        ctrl = controller_mod.LiquidGlassController()
        gate = threading.Event()
        started = threading.Event()

        def _blocking_build(*_a, **_kw):
            started.set()
            gate.wait(timeout=5.0)
            raise RuntimeError("boom")

        monkeypatch.setattr(text_mixin_mod, "build_typecode_from_text_with_options", _blocking_build)
        done = threading.Event()
        monkeypatch.setattr(
            ctrl,
            "_emit",
            lambda name, _payload: done.set() if name == "text_json_done" else None,
        )

        first = ctrl.text_generate_typed({"text": "A", "script": "universal"})
        assert first["ok"] is True
        assert started.wait(timeout=3.0)

        second = ctrl.text_generate_typed({"text": "B", "script": "universal"})
        assert second["ok"] is False
        assert "already running" in second["error"].lower()

        gate.set()
        assert done.wait(timeout=3.0)
        # Wait briefly for finally: to clear _text_running
        for _ in range(50):
            with ctrl._text_lock:
                if not ctrl._text_running:
                    break
            threading.Event().wait(0.01)
        assert ctrl._text_running is False

    def test_region_restore_checkpoint_holds_busy_guard(
        self, isolated_prefs, tmp_path, monkeypatch
    ):
        ctrl = controller_mod.LiquidGlassController()
        ctrl.region_output_dir = tmp_path
        inside_running = {}

        def _fake_restore(_dir, _idx):
            with ctrl._region_lock:
                inside_running["value"] = ctrl.region_running
            raise RuntimeError("restore boom")

        monkeypatch.setattr(region_mixin_mod, "region_restore_checkpoint", _fake_restore)
        res = ctrl.region_restore_checkpoint(0)
        assert res["ok"] is False
        assert inside_running["value"] is True
        assert ctrl.region_running is False
