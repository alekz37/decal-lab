from __future__ import annotations

import io
import json
import sys
import threading
import time

import pytest
from PIL import Image

import ui_preferences
import ui_bridge.controller as controller_mod
from ui_bridge.controller import LiquidGlassController


@pytest.fixture
def isolated_prefs(tmp_path, monkeypatch):
    path = tmp_path / "settings" / "ui_preferences.json"
    monkeypatch.setattr(ui_preferences, "PREFERENCES_PATH", path)
    return path


class TestLiquidGlassController:
    def test_initial_state_shape(self, isolated_prefs):
        ctrl = LiquidGlassController()
        state = ctrl.get_initial_state()
        assert state["glass_mode"] == "full"
        assert state["lang"] == "en"
        assert isinstance(state["settings"], list)
        assert isinstance(state["engines"], list) and len(state["engines"]) == 2
        assert "generate_tab" in state["translations"]
        assert "import_tab" in state["translations"]
        assert len(state["languages"]) == 7

    def test_preferences_roundtrip(self, isolated_prefs):
        ctrl = LiquidGlassController()
        lang_res = ctrl.set_language("es")
        assert lang_res["lang"] == "es"
        assert "generate_tab" in lang_res["translations"]

        glass_res = ctrl.set_glass_mode("eco")
        assert glass_res["glass_mode"] == "eco"

        eng_res = ctrl.set_engine("legacy")
        assert eng_res["selected_engine"] == "legacy"

        jobs_res = ctrl.set_parallel_jobs(3)
        assert jobs_res["parallel_jobs"] == 3

        reloaded = ui_preferences.load_ui_preferences()
        assert reloaded["ui_language"] == "es"
        assert reloaded["ui_glass_mode"] == "eco"
        assert reloaded["generator_engine"] == "legacy"
        assert reloaded["generator_parallel_jobs"] == 3

    def test_image_and_json_queue_dedup(self, isolated_prefs, tmp_path):
        img1 = tmp_path / "dir_a" / "car.png"
        img2 = tmp_path / "dir_b" / "car.png"
        img1.parent.mkdir(parents=True)
        img2.parent.mkdir(parents=True)
        Image.new("RGB", (32, 32), (20, 120, 240)).save(img1)
        Image.new("RGB", (32, 32), (240, 80, 20)).save(img2)

        ctrl = LiquidGlassController()
        res = ctrl.add_image_paths([str(img1), str(img2)])
        assert len(res["images"]) == 1
        assert res["warning"] != ""

        rm_res = ctrl.remove_image(str(img1))
        assert rm_res["images"] == []

        json_file = tmp_path / "sample.json"
        json_file.write_text('{"shapes":[]}', encoding="utf-8")
        j_res = ctrl.add_json_paths([str(json_file), str(json_file)])
        assert len(j_res["json_files"]) == 1
        assert ctrl.remove_json(str(json_file))["json_files"] == []

    def test_get_preview_returns_png_data_url(self, isolated_prefs, tmp_path):
        img = tmp_path / "preview.png"
        Image.new("RGB", (48, 32), (66, 165, 255)).save(img)

        ctrl = LiquidGlassController()
        res = ctrl.get_preview("image", str(img))
        assert res["ok"] is True
        assert res["data_url"].startswith("data:image/png;base64,")

    def test_get_ingame_preview_data_vector_json(self, isolated_prefs, tmp_path):
        json_file = tmp_path / "vinyl.json"
        json_file.write_text(
            '{"shapes":['
            '{"type":1,"data":[0,0,200,100],"color":[0,0,0,0],"score":0},'
            '{"type":1,"data":[50,40,20,10],"color":[255,10,20,255],"score":1},'
            '{"type":2,"data":[80,30,40,16,30],"color":[100,255,80,220],"score":1.5},'
            '{"type":16,"data":[100,50,30,15,45],"color":[10,200,255,128],"score":2},'
            '{"type":1,"data":[10,10,10,10],"color":[0,0,0,0],"score":3}'
            ']}',
            encoding="utf-8",
        )

        ctrl = LiquidGlassController()
        res = ctrl.get_ingame_preview_data("json", str(json_file))
        assert res["ok"] is True
        assert res["mode"] == "vector"
        assert res["width"] == 200
        assert res["height"] == 100
        assert res["background"] == [0, 0, 0, 0]
        assert res["layer_count"] == 3
        assert res["shapes"][0] == [1, 255, 10, 20, 255, 50.0, 40.0, 20.0, 10.0]
        assert res["shapes"][1] == [2, 100, 255, 80, 220, 80.0, 30.0, 40.0, 16.0, 30.0]
        assert res["shapes"][2] == [16, 10, 200, 255, 128, 100.0, 50.0, 30.0, 15.0, 45.0]

    def test_get_ingame_preview_data_image_rgba(self, isolated_prefs, tmp_path):
        img = tmp_path / "logo.png"
        Image.new("RGBA", (64, 40), (255, 0, 128, 180)).save(img)

        ctrl = LiquidGlassController()
        res = ctrl.get_ingame_preview_data("image", str(img))
        assert res["ok"] is True
        assert res["mode"] == "raster"
        assert res["kind"] == "image"
        assert res["width"] == 64
        assert res["height"] == 40
        assert res["data_url"].startswith("data:image/png;base64,")

    def test_get_ingame_preview_data_missing_file(self, isolated_prefs, tmp_path):
        ctrl = LiquidGlassController()
        res = ctrl.get_ingame_preview_data("json", str(tmp_path / "does_not_exist.json"))
        assert res["ok"] is False

    def test_start_generate_uses_resolved_turbo_exe(self, isolated_prefs, tmp_path, monkeypatch):
        turbo_exe = tmp_path / "forza-painter-turbo.exe"
        turbo_exe.write_bytes(b"MZ")
        missing_legacy = tmp_path / "missing-legacy.exe"
        img = tmp_path / "sample.png"
        Image.new("RGB", (16, 16), (255, 0, 0)).save(img)

        monkeypatch.setattr(controller_mod, "GENERATOR_EXE", missing_legacy)
        monkeypatch.setattr(controller_mod, "resolve_generator_exe", lambda _eng: turbo_exe)
        monkeypatch.setattr(controller_mod, "turbo_generator_available", lambda: True)

        ctrl = LiquidGlassController()
        ctrl.selected_engine_key = "turbo"
        ctrl.images = [img]

        started = threading.Event()

        def fake_worker(_setting, _jobs):
            started.set()

        monkeypatch.setattr(ctrl, "_generate_worker", fake_worker)
        res = ctrl.start_generate({})
        assert res["ok"] is True
        assert started.wait(timeout=1.0)

    def test_refresh_processes_preserves_selected_pid_game(self, isolated_prefs, monkeypatch):
        ctrl = LiquidGlassController()
        fake_procs = [
            {"label": "FH5 (pid 101)", "profile": "fh5", "pid": 101},
            {"label": "FH6 (pid 202)", "profile": "fh6", "pid": 202},
        ]
        app_mod = controller_mod._app_helpers()
        monkeypatch.setattr(app_mod, "game_processes", lambda: fake_procs)
        ctrl.selected_pid_label = "FH6 (pid 202)"
        ctrl.selected_game = "fh5"

        payload = ctrl.refresh_processes()
        assert payload["selected_pid"] == "FH6 (pid 202)"
        assert payload["selected_game"] == "fh6"

    def test_run_helper_subprocess_times_out_without_newline(self, isolated_prefs):
        ctrl = LiquidGlassController()
        t0 = time.monotonic()
        code = ctrl._run_helper_subprocess(
            [sys.executable, "-c", "import time; time.sleep(5)"],
            timeout=1,
        )
        elapsed = time.monotonic() - t0
        assert code == 124
        assert elapsed < 3.5

    def test_legacy_ui_launcher_removed(self, isolated_prefs):
        ctrl = LiquidGlassController()
        assert not hasattr(ctrl, "launch_legacy_ui")

    def test_region_set_image_and_state(self, isolated_prefs, tmp_path):
        img = tmp_path / "region_src.png"
        Image.new("RGB", (96, 64), (10, 180, 220)).save(img)

        ctrl = LiquidGlassController()
        res = ctrl.region_set_image(str(img))
        assert res["ok"] is True
        assert res["width"] == 96
        assert res["height"] == 64
        assert res["data_url"].startswith("data:image/png;base64,")

        st = ctrl.region_get_state()
        assert st["image_name"] == "region_src.png"
        assert st["is_first_pass_done"] is False
        assert st["running"] is False

        fail = ctrl.region_start_pass({"region_layers": 100, "shapes": []})
        assert fail["ok"] is False

    def test_text_bootstrap_char_library_color_and_estimate(self, isolated_prefs):
        ctrl = LiquidGlassController()
        boot = ctrl.text_get_bootstrap()
        assert len(boot["scripts"]) == 4
        assert len(boot["presets"]) >= 4
        assert "latin_extended" in boot["char_libraries"]

        bench = ctrl.text_random_benchmark("universal")
        assert isinstance(bench["text"], str) and len(bench["text"]) > 0

        lib = ctrl.text_get_char_library("hiragana", page=0, query="")
        assert lib["ok"] is True
        assert len(lib["chars"]) > 10

        saved = ctrl.text_save_color(255, 64, 32, 200)
        assert saved["ok"] is True
        assert saved["color"]["hex"] == "#ff4020"
        assert len(saved["color"]["forza"]) == 3

        cov = ctrl.text_check_coverage("FH6", "", "universal")
        assert cov["ok"] is True

        est = ctrl.text_estimate_layers({"text": "HI", "script": "universal", "cell_size": 4})
        assert est["ok"] is True
        assert est["total"] > 0

    def test_text_generate_typed_end_to_end(self, isolated_prefs, tmp_path, monkeypatch):
        import asset_workspace
        import ui_bridge.text_mixin as text_mixin_mod

        ws_root = tmp_path / "text-vinyl"
        monkeypatch.setattr(asset_workspace, "TEXT_VINYL_WORKSPACE_ROOT", ws_root)
        monkeypatch.setattr(text_mixin_mod, "TEXT_VINYL_WORKSPACE_ROOT", ws_root)

        ctrl = LiquidGlassController()
        done_event = threading.Event()
        captured = {}

        def fake_emit(name, payload):
            if name == "text_json_done":
                captured["payload"] = payload
                done_event.set()

        monkeypatch.setattr(ctrl, "_emit", fake_emit)
        res = ctrl.text_generate_typed({"text": "A", "script": "universal", "cell_size": 4})
        assert res["ok"] is True
        assert done_event.wait(timeout=15.0)
        assert captured["payload"]["ok"] is True
        assert (tmp_path / "text-vinyl").exists()
        assert len(ctrl.text_json_files) == 1

    def test_export_candidate_validation_and_error_guards(self, isolated_prefs):
        ctrl = LiquidGlassController()
        assert ctrl._candidate_rejection({"valid_ptrs": 100, "sample_ok_count": 8}, 100, False) == ""
        assert "valid_ptrs" in ctrl._candidate_rejection({"valid_ptrs": 10, "sample_ok_count": 8}, 100, False)
        assert "circle_template_check" in ctrl._candidate_rejection(
            {"valid_ptrs": 100, "sample_ok_count": 8, "shape_id_counts_all": {"102": 10}},
            100,
            True,
        )

        bad_count = ctrl.start_full_shape_export({"layer_count": "0"})
        assert bad_count["ok"] is False
        assert bad_count["missing_layer_count"] is True

    def test_set_engine_reloads_engine_scoped_presets(self, isolated_prefs):
        ctrl = LiquidGlassController()
        turbo_res = ctrl.set_engine("turbo")
        assert turbo_res["selected_engine"] == "turbo"
        assert len(turbo_res["settings"]) == 6
        assert "balanced" in turbo_res["selected_profile_label"].lower()

        legacy_res = ctrl.set_engine("legacy")
        assert legacy_res["selected_engine"] == "legacy"
        assert len(legacy_res["settings"]) == 7

        turbo_labels = {s["label"] for s in turbo_res["settings"]}
        legacy_labels = {s["label"] for s in legacy_res["settings"]}
        assert turbo_labels.isdisjoint(legacy_labels)

    def test_stop_generate_does_not_poison_shutdown_event(self, isolated_prefs):
        ctrl = LiquidGlassController()
        with ctrl.generation_lock:
            ctrl.generation_running = True
        res = ctrl.stop_generate()
        assert res["ok"] is True
        assert ctrl.generation_cancel_event.is_set()
        assert not ctrl.shutdown_event.is_set()
        assert controller_mod._is_generation_stopped(ctrl) is True

    def test_save_custom_preset_preserves_turbo_keys(self, isolated_prefs, tmp_path, monkeypatch):
        import generator_backend

        user_dir = tmp_path / "user-settings"
        monkeypatch.setattr(generator_backend, "USER_SETTINGS_DIR", user_dir)
        monkeypatch.setattr(controller_mod, "USER_SETTINGS_DIR", user_dir)

        ctrl = LiquidGlassController()
        ctrl.set_engine("turbo")
        res = ctrl.save_custom_preset(
            "my-turbo-test",
            ctrl.selected_profile_label,
            {
                "stopAt": "1500",
                "maxResolution": "1200",
                "randomSamples": "64000",
                "mutatedSamples": "128",
                "saveAt": "500,1000,1500",
                "preprocessMode": "none",
                "shapeMode": "ellipses",
                "batchK": "4",
                "perceptualWeight": "0.65",
            },
        )
        assert res["ok"] is True
        saved_ini = user_dir / "my-turbo-test.ini"
        parsed = generator_backend.parse_settings(saved_ini)
        assert parsed["shapeMode"] == "ellipses"
        assert parsed["batchK"] == "4"
        assert parsed["perceptualWeight"] == "0.65"

    def test_friendly_generator_line_tracks_v4_shapes_and_polish(self, isolated_prefs):
        ctrl = LiquidGlassController()
        for label in (
            "right triangle",
            "quarter circle",
            "concave corner",
            "quarter arc",
            "radial gradient",
            "linear gradient",
        ):
            line = f"[42/500] Added {label} #42 (delta 0.001234)"
            assert ctrl._friendly_generator_line(line) == "Generated layer 42/500"
        assert "Recycled" in (ctrl._friendly_generator_line("[150/500] Recycled 3 occluded/low-impact layer(s)") or "")
        assert "Post-pass color polish" in (ctrl._friendly_generator_line("[500/500] Post-pass color polish refined 12 layer(s)") or "")

    def test_stop_generate_with_live_worker_defers_running_false_clear(self, isolated_prefs):
        import threading

        ctrl = LiquidGlassController()
        emitted = []
        ctrl._emit = lambda ev, data: emitted.append((ev, data))
        gate = threading.Event()

        def _fake_worker():
            gate.wait(timeout=2.0)

        t = threading.Thread(target=_fake_worker, daemon=True)
        t.start()
        try:
            with ctrl.generation_lock:
                ctrl.generation_running = True
                ctrl.generation_thread = t
            res = ctrl.stop_generate()
            assert res["ok"] is True
            assert any(ev == "status" and d.get("state") == "stopping" and d.get("generation_running") is True for ev, d in emitted)
        finally:
            gate.set()
            t.join(timeout=2.0)

    def test_all_html_data_i18n_keys_present_across_all_locales(self):
        import re
        from pathlib import Path
        import i18n
        from app import LANGUAGES

        html = (Path(__file__).resolve().parents[1] / "src" / "webui" / "index.html").read_text(encoding="utf-8")
        keys = set(re.findall(r'data-i18n="([^"]+)"', html))
        assert sorted(k for k in keys if k not in i18n.TEXT["en"]) == []
        new_keys = (
            "custom_enable_gradients",
            "custom_enable_skew",
            "text_char_library_button",
            "text_coverage_apply",
            "text_layer_estimate_idle",
        )
        for locale in LANGUAGES.values():
            missing_direct = sorted(k for k in keys if k not in i18n.TEXT[locale])
            assert missing_direct == [], f"Locale {locale} missing direct i18n keys: {missing_direct}"
            merged = controller_mod._merged_translations(locale)
            missing_merged = sorted(k for k in keys if k not in merged)
            assert missing_merged == [], f"Locale {locale} missing merged i18n keys: {missing_merged}"
            missing_new = sorted(k for k in new_keys if k not in i18n.TEXT[locale])
            assert missing_new == [], f"Locale {locale} missing new i18n keys: {missing_new}"
            missing_parity = sorted(k for k in i18n.TEXT["en"] if k not in i18n.TEXT[locale])
            assert missing_parity == [], f"Locale {locale} missing English i18n keys: {missing_parity}"

    def test_region_pass_worker_clears_running_before_emitting_region_done(self, isolated_prefs, monkeypatch, tmp_path):
        from PIL import Image
        import ui_bridge.region_mixin as region_mixin_mod

        ctrl = LiquidGlassController()
        ctrl.region_running = True
        observed_states = []
        ctrl._emit = lambda ev, data: observed_states.append((ev, dict(data), ctrl.region_running))
        monkeypatch.setattr(region_mixin_mod, "prepare_region_pass", lambda **kw: {"error": "boom"})

        ctrl._region_pass_worker(tmp_path, 50, Image.new("L", (16, 16), 255))
        done_events = [(d, run_flag) for ev, d, run_flag in observed_states if ev == "region_done"]
        assert len(done_events) == 1
        payload, running_when_emitted = done_events[0]
        assert running_when_emitted is False
        assert payload["state"]["running"] is False
        assert payload["ok"] is False

    def test_polygon_points_quarter_circle_and_arc_parity(self):
        import app as app_mod
        from geometry_json import ShapeType

        for shape_type in (ShapeType.QUARTER_CIRCLE, ShapeType.QUARTER_ARC):
            pts = app_mod._polygon_points_for_shape(int(shape_type), 100.0, 100.0, 40.0, 40.0, 0.0, 1.0)
            assert pts
            assert all(80.0 - 1e-6 <= px <= 120.0 + 1e-6 and 80.0 - 1e-6 <= py <= 120.0 + 1e-6 for px, py in pts)
            assert max(py for _, py in pts) > 119.0

    def test_game_io_concurrency_guard_blocks_concurrent_import(self, isolated_prefs, monkeypatch, tmp_path):
        ctrl = LiquidGlassController()
        sample_json = tmp_path / "design.json"
        sample_json.write_text('{"shapes":[]}', encoding="utf-8")
        ctrl.json_files = [sample_json]
        monkeypatch.setattr(ctrl, "_ensure_live_game_pid", lambda game, pid_text: 1234)
        assert ctrl._acquire_game_io() is True
        try:
            res = ctrl.start_import({"layer_count": "10"})
            assert res["ok"] is False
            assert "already running" in res["error"].lower()
        finally:
            ctrl._release_game_io()

    def test_region_restore_checkpoint_rejected_while_region_running(self, isolated_prefs):
        ctrl = LiquidGlassController()
        ctrl.region_running = True
        res = ctrl.region_restore_checkpoint(0)
        assert res["ok"] is False

    def test_start_generate_resets_generation_running_on_setup_exception(self, isolated_prefs, monkeypatch, tmp_path):
        img = tmp_path / "img.png"
        img.write_bytes(b"png")
        ctrl = LiquidGlassController()
        ctrl.images = [img]
        monkeypatch.setattr(ctrl, "_selected_setting", lambda label: {"path": tmp_path / "p.ini"})

        def _boom(*_a, **_kw):
            raise OSError("disk full")

        monkeypatch.setattr(controller_mod, "write_custom_settings", _boom)
        res = ctrl.start_generate({"use_custom": True, "custom_values": {"stopAt": "100"}})
        assert res["ok"] is False
        assert "disk full" in res["error"]
        assert ctrl.generation_running is False

    def test_register_generator_proc_terminates_if_already_stopped(self, isolated_prefs, monkeypatch):
        ctrl = LiquidGlassController()
        terminated = []
        monkeypatch.setattr(ctrl, "_terminate_process", lambda proc: terminated.append(proc))
        ctrl.generation_cancel_event.set()
        fake_proc = object()
        ctrl._register_generator_proc(fake_proc)
        assert terminated == [fake_proc]
        assert fake_proc not in ctrl.current_generator_procs

    def test_start_auto_locate_emits_failure_and_releases_lock_on_exception(self, isolated_prefs, monkeypatch):
        ctrl = LiquidGlassController()
        emitted = []
        ctrl._emit = lambda ev, data: emitted.append((ev, data))
        monkeypatch.setattr(ctrl, "_ensure_live_game_pid", lambda game, pid_text: 4321)

        def _boom(*_a, **_kw):
            raise RuntimeError("probe crashed")

        monkeypatch.setattr(ctrl, "_auto_locate_worker", _boom)
        res = ctrl.start_auto_locate({"game": "fh6", "layer_count": "10"})
        assert res["ok"] is True

        import time
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline and not any(ev == "auto_locate_done" for ev, _ in emitted):
            time.sleep(0.01)

        done_events = [d for ev, d in emitted if ev == "auto_locate_done"]
        assert len(done_events) == 1
        assert done_events[0]["ok"] is False
        assert any(ev == "status" and d.get("state") == "failed" for ev, d in emitted)
        assert ctrl._acquire_game_io() is True
        ctrl._release_game_io()

    def test_start_import_emits_failed_and_preserves_state_when_busy(self, isolated_prefs, monkeypatch, tmp_path):
        ctrl = LiquidGlassController()
        sample_json = tmp_path / "design.json"
        sample_json.write_text('{"shapes":[]}', encoding="utf-8")
        ctrl.json_files = [sample_json]
        ctrl.layer_count = "77"
        ctrl.count_address = "0x111"
        emitted = []
        ctrl._emit = lambda ev, data: emitted.append((ev, data))
        monkeypatch.setattr(ctrl, "_ensure_live_game_pid", lambda game, pid_text: 4321)

        # Busy lock must not mutate layer_count or count_address
        assert ctrl._acquire_game_io() is True
        try:
            busy_res = ctrl.start_import({"layer_count": "999", "count_address": "0x999"})
            assert busy_res["ok"] is False
            assert ctrl.layer_count == "77"
            assert ctrl.count_address == "0x111"
        finally:
            ctrl._release_game_io()

        # Worker exception must release lock and emit failed status
        def _boom(*_a, **_kw):
            raise RuntimeError("import crashed")

        monkeypatch.setattr(ctrl, "_import_worker", _boom)
        res = ctrl.start_import({"layer_count": "10"})
        assert res["ok"] is True

        import time
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline and not any(ev == "status" and d.get("state") == "failed" for ev, d in emitted):
            time.sleep(0.01)

        assert any(ev == "status" and d.get("state") == "failed" for ev, d in emitted)
        assert ctrl._acquire_game_io() is True
        ctrl._release_game_io()

    def test_sequential_turbo_multi_image_uses_batch_manifest(self, isolated_prefs, monkeypatch, tmp_path):
        img_a = tmp_path / "alpha.png"
        img_b = tmp_path / "beta.png"
        Image.new("RGB", (32, 32), (255, 0, 0)).save(img_a)
        Image.new("RGB", (32, 32), (0, 255, 0)).save(img_b)
        ini_path = tmp_path / "turbo.ini"
        ini_path.write_text("stopAt = 10\n", encoding="utf-8")

        gen_img_dir = tmp_path / "gen_img"
        gen_out_dir = tmp_path / "gen_out"
        custom_dir = tmp_path / "custom"
        prev_dir = tmp_path / "previews"
        data_root = tmp_path / "data_root"
        turbo_exe = tmp_path / "forza-painter-turbo.exe"
        turbo_exe.write_bytes(b"MZ")

        import generator_backend as gb_mod
        monkeypatch.setattr(gb_mod, "PREVIEW_DIR", prev_dir)
        monkeypatch.setattr(gb_mod, "GENERATED_OUTPUT_DIR", gen_out_dir)
        monkeypatch.setattr(controller_mod, "GENERATED_IMAGE_DIR", gen_img_dir)
        monkeypatch.setattr(controller_mod, "GENERATED_OUTPUT_DIR", gen_out_dir)
        monkeypatch.setattr(controller_mod, "CUSTOM_SETTINGS_DIR", custom_dir)
        monkeypatch.setattr(controller_mod, "DATA_ROOT", data_root)
        monkeypatch.setattr(controller_mod, "turbo_generator_available", lambda: True)
        monkeypatch.setattr(controller_mod, "resolve_generator_exe", lambda _eng: turbo_exe)

        captured = {}

        class FakeBatchProc:
            def __init__(self, cmd):
                manifest_file = tmp_path / "missing"
                for i, tok in enumerate(cmd):
                    if tok == "-batch-manifest":
                        manifest_file = type(tmp_path)(cmd[i + 1])
                captured["cmd"] = list(cmd)
                captured["manifest_path"] = manifest_file
                captured["manifest"] = json.loads(manifest_file.read_text(encoding="utf-8"))
                for job in captured["manifest"]["jobs"]:
                    out_json = type(tmp_path)(f"{job['output']}.json")
                    out_json.parent.mkdir(parents=True, exist_ok=True)
                    out_json.write_text('{"shapes":[{"type":1,"data":[0,0,32,32],"color":[0,0,0,255]}]}', encoding="utf-8")
                self.stdout = io.StringIO(
                    "OpenCL: Selected device \"Mock GPU\"\n"
                    "BATCH_JOB_START:0:0\n"
                    "[1/10] Added rotated ellipse #1 (delta -1.000000)\n"
                    "BATCH_JOB_DONE:0:0\n"
                    "BATCH_JOB_START:1:1\n"
                    "[1/10] Added rotated ellipse #1 (delta -2.000000)\n"
                    "BATCH_JOB_DONE:1:1\n"
                    "BATCH_RESULTS_JSON:[]\n"
                    "FINISHED\n"
                )
                self.returncode = 0
                self.pid = 777

            def poll(self):
                return self.returncode

        ctrl = LiquidGlassController()
        ctrl.selected_engine_key = "turbo"
        emitted = []
        ctrl._emit = lambda ev, data: emitted.append((ev, data))
        popen_calls = []

        def fake_popen(cmd, **_kw):
            popen_calls.append(cmd)
            return FakeBatchProc(cmd)

        monkeypatch.setattr(ctrl, "_popen_registered", fake_popen)
        outcome = ctrl._run_sequential_generations(
            [img_a, img_b],
            gb_mod.SettingProfile(index=1, source="bundled", path=ini_path, label="Turbo", values={"stopAt": "10"}),
            {},
        )
        assert outcome == "done"
        assert len(popen_calls) == 1
        assert "-batch-manifest" in captured["cmd"]
        assert len(captured["manifest"]["jobs"]) == 2
        assert not captured["manifest_path"].exists()
        assert len(ctrl.outputs) == 2
        assert len(ctrl.json_files) == 2
        assert len([e for e, _ in emitted if e == "outputs_updated"]) == 2

    def test_sequential_single_image_and_legacy_bypass_batch_manifest(self, isolated_prefs, monkeypatch, tmp_path):
        img_a = tmp_path / "a.png"
        img_b = tmp_path / "b.png"
        img_a.write_bytes(b"png")
        img_b.write_bytes(b"png")

        ctrl = LiquidGlassController()
        monkeypatch.setattr(controller_mod, "turbo_generator_available", lambda: True)
        calls = []
        monkeypatch.setattr(ctrl, "_run_one_generation", lambda img, *_a, **_kw: calls.append(img) or "done")
        monkeypatch.setattr(ctrl, "_run_turbo_batch_generations", lambda *_a, **_kw: (_ for _ in ()).throw(AssertionError("should not batch")))

        ctrl.selected_engine_key = "turbo"
        assert ctrl._run_sequential_generations([img_a], {"path": tmp_path / "t.ini"}, {}) == "done"
        assert calls == [img_a]

        calls.clear()
        ctrl.selected_engine_key = "legacy"
        assert ctrl._run_sequential_generations([img_a, img_b], {"path": tmp_path / "l.ini"}, {}) == "done"
        assert calls == [img_a, img_b]

    def test_turbo_batch_generations_stop_mid_run(self, isolated_prefs, monkeypatch, tmp_path):
        img_a = tmp_path / "a.png"
        img_b = tmp_path / "b.png"
        Image.new("RGB", (16, 16), (10, 20, 30)).save(img_a)
        Image.new("RGB", (16, 16), (30, 20, 10)).save(img_b)
        ini_path = tmp_path / "turbo.ini"
        ini_path.write_text("stopAt = 10\n", encoding="utf-8")

        import generator_backend as gb_mod
        monkeypatch.setattr(gb_mod, "PREVIEW_DIR", tmp_path / "previews")
        monkeypatch.setattr(gb_mod, "GENERATED_OUTPUT_DIR", tmp_path / "gen_out")
        monkeypatch.setattr(controller_mod, "GENERATED_IMAGE_DIR", tmp_path / "gen_img")
        monkeypatch.setattr(controller_mod, "GENERATED_OUTPUT_DIR", tmp_path / "gen_out")
        monkeypatch.setattr(controller_mod, "CUSTOM_SETTINGS_DIR", tmp_path / "custom")
        monkeypatch.setattr(controller_mod, "DATA_ROOT", tmp_path / "data_root")
        monkeypatch.setattr(controller_mod, "turbo_generator_available", lambda: True)
        turbo_exe = tmp_path / "forza-painter-turbo.exe"
        turbo_exe.write_bytes(b"MZ")
        monkeypatch.setattr(controller_mod, "resolve_generator_exe", lambda _eng: turbo_exe)

        class HangingBatchProc:
            def __init__(self):
                self.stdout = io.StringIO("")
                self.returncode = None
                self.pid = 888

            def poll(self):
                return self.returncode

        proc = HangingBatchProc()
        terminated = []
        ctrl = LiquidGlassController()
        ctrl.selected_engine_key = "turbo"
        monkeypatch.setattr(ctrl, "_popen_registered", lambda *_a, **_kw: proc)
        monkeypatch.setattr(ctrl, "_terminate_process", lambda p: terminated.append(p))

        def cancel_soon():
            time.sleep(0.05)
            ctrl.generation_cancel_event.set()

        t = threading.Thread(target=cancel_soon, daemon=True)
        t.start()
        outcome = ctrl._run_sequential_generations(
            [img_a, img_b],
            gb_mod.SettingProfile(index=1, source="bundled", path=ini_path, label="Turbo", values={}),
            {},
        )
        t.join(timeout=1.0)
        assert outcome == "stopped"
        assert terminated == [proc]
