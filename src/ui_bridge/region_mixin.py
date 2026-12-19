"""Region Paint workflow mixin for LiquidGlassController."""

from __future__ import annotations

import base64
from datetime import datetime
import io
import os
from pathlib import Path
import queue
import subprocess
import threading
import time
from typing import Any

from PIL import Image

from app_paths import DATA_ROOT
from generator_backend import (
    GENERATOR_POLL_SLEEP_SECONDS,
    GENERATOR_PREVIEW_SCAN_SECONDS,
    resolve_generator_exe,
)
from i18n import tr
from region_painter.image_processor import mask_from_canvas_shapes
from region_painter.state_manager import StateManager
from region_painter.workflow import (
    finalize as region_finalize,
    finalize_first_pass,
    finalize_region_pass,
    get_status as region_get_status,
    prepare_first_pass,
    prepare_region_pass,
    restore_checkpoint as region_restore_checkpoint,
)


def _encode_png_data_url(path: Path | None, max_dim: int = 1280) -> tuple[str, int, int] | None:
    if path is None or not Path(path).is_file():
        return None
    try:
        with Image.open(path) as img:
            rgba = img.convert("RGBA")
            orig_w, orig_h = rgba.size
            if max(orig_w, orig_h) > max_dim:
                scale = max_dim / float(max(orig_w, orig_h))
                rgba = rgba.resize(
                    (max(1, int(round(orig_w * scale))), max(1, int(round(orig_h * scale)))),
                    Image.Resampling.LANCZOS,
                )
            buf = io.BytesIO()
            rgba.save(buf, format="PNG")
            return "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode("ascii"), orig_w, orig_h
    except Exception:
        return None


class RegionPaintMixin:
    """Handles iterative region-focused painting passes, masks, and checkpoints."""

    def _init_region_state(self) -> None:
        self.region_image_path: Path | None = None
        self.region_output_dir: Path | None = None
        self.region_running = False
        self.region_stop_event = threading.Event()
        self.region_proc: subprocess.Popen | None = None
        self.region_last_preview: Path | None = None
        self.region_last_heatmap: Path | None = None
        self._region_lock = threading.Lock()

    def region_pick_image(self) -> dict[str, Any]:
        paths = self._file_dialog_open(
            False,
            ("Images (*.png;*.jpg;*.jpeg;*.bmp)", "All files (*.*)"),
        )
        if not paths:
            return {"ok": False, "cancelled": True}
        return self.region_set_image(paths[0])

    def region_set_image(self, path_str: str) -> dict[str, Any]:
        with self._region_lock:
            if self.region_running:
                return {"ok": False, "error": "Region Paint is currently running."}
        path = Path(path_str)
        if not path.is_file():
            return {"ok": False, "error": "Image file not found."}
        encoded = _encode_png_data_url(path, max_dim=1400)
        if encoded is None:
            return {"ok": False, "error": "Could not decode image."}
        data_url, orig_w, orig_h = encoded
        with self._region_lock:
            if self.region_running:
                return {"ok": False, "error": "Region Paint is currently running."}
            self.region_image_path = path
            self.region_output_dir = None
            self.region_last_preview = None
            self.region_last_heatmap = None
        self._log_line(f"Region Paint: loaded image {path.name} ({orig_w}×{orig_h}).")
        return {
            "ok": True,
            "path": str(path),
            "name": path.name,
            "width": orig_w,
            "height": orig_h,
            "data_url": data_url,
            "state": self.region_get_state(),
        }

    def region_get_state(self) -> dict[str, Any]:
        state_data: dict[str, Any] = {
            "image_path": str(self.region_image_path) if self.region_image_path else "",
            "image_name": self.region_image_path.name if self.region_image_path else "",
            "output_dir": str(self.region_output_dir) if self.region_output_dir else "",
            "running": self.region_running,
            "is_first_pass_done": False,
            "total_budget": 0,
            "used_layers": 0,
            "remaining": 0,
            "working_width": 0,
            "working_height": 0,
            "checkpoints": [],
            "active_checkpoint_index": -1,
            "base_json": "",
        }
        if self.region_output_dir and self.region_output_dir.exists():
            try:
                status = region_get_status(self.region_output_dir)
                mgr = StateManager(self.region_output_dir)
                state_data.update(
                    {
                        "is_first_pass_done": bool(status.get("is_first_pass_done")),
                        "total_budget": int(status.get("total_budget") or 0),
                        "used_layers": int(status.get("used_layers") or 0),
                        "remaining": int(status.get("remaining") or 0),
                        "working_width": mgr.working_width,
                        "working_height": mgr.working_height,
                        "checkpoints": list(status.get("passes") or []),
                        "active_checkpoint_index": int(status.get("active_checkpoint_index", -1)),
                        "base_json": mgr.base_json,
                    }
                )
            except Exception:
                pass
        return state_data

    def region_start_first_pass(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        with self._region_lock:
            if self.region_running:
                return {"ok": False, "error": "Region Paint is already running."}
            if not self.region_image_path or not self.region_image_path.is_file():
                msg = tr(self.lang, "region_no_image")
                self._log_line(msg)
                return {"ok": False, "error": msg}

            profile_label = str(payload.get("profile_label") or self.selected_profile_label)
            setting = self._selected_setting(profile_label)
            if not setting:
                return {"ok": False, "error": "No quality profile selected."}

            try:
                total_budget = int(payload.get("total_budget") or 2000)
                first_layers = int(payload.get("first_layers") or 1000)
            except (TypeError, ValueError):
                return {"ok": False, "error": "Invalid layer budget values."}

            if total_budget <= 0 or first_layers <= 0:
                return {"ok": False, "error": "Layer counts must be positive."}
            if first_layers > total_budget:
                msg = (
                    f"Region Paint: First-pass layers ({first_layers}) exceed "
                    f"total budget ({total_budget})."
                )
                self._log_line(msg)
                return {"ok": False, "error": msg}

            output_dir = (
                DATA_ROOT
                / "runtime"
                / "region-painter"
                / f"{self.region_image_path.stem}-{datetime.now().strftime('%Y%m%d-%H%M%S')}"
            )
            self.region_output_dir = output_dir
            self.region_running = True
            self.region_stop_event.clear()
            self.region_last_preview = None
            self.region_last_heatmap = None

        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})
        self._log_line("Region Paint: first pass starting...")
        threading.Thread(
            target=self._region_first_pass_worker,
            args=(self.region_image_path, setting, first_layers, total_budget, output_dir),
            daemon=True,
        ).start()
        return {"ok": True, "output_dir": str(output_dir)}

    def region_start_pass(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        with self._region_lock:
            if self.region_running:
                return {"ok": False, "error": "Region Paint is already running."}
            if not self.region_output_dir or not self.region_output_dir.exists():
                msg = tr(self.lang, "region_no_first_pass")
                self._log_line(msg)
                return {"ok": False, "error": msg}

            state = StateManager(self.region_output_dir)
            if not state.is_first_pass_done:
                msg = tr(self.lang, "region_no_first_pass")
                self._log_line(msg)
                return {"ok": False, "error": msg}

            shapes = list(payload.get("shapes") or [])
            points = payload.get("points")
            if not shapes and isinstance(points, list) and len(points) >= 3:
                # Native UI sends a polygon in normalized (0..1) image coordinates.
                ww = max(1, int(state.working_width))
                wh = max(1, int(state.working_height))
                normalized = bool(payload.get("normalized", True))
                flat: list[float] = []
                for pt in points:
                    try:
                        px, py = float(pt[0]), float(pt[1])
                    except (TypeError, ValueError, IndexError):
                        continue
                    if normalized:
                        px, py = px * ww, py * wh
                    flat.extend([px, py])
                if len(flat) >= 6:
                    shapes = [{"tool": "polygon", "coords": flat, "exclude": False}]
            if not shapes:
                msg = tr(self.lang, "region_no_mask")
                self._log_line(msg)
                return {"ok": False, "error": msg}

            try:
                region_layers = int(payload.get("region_layers") or payload.get("layers") or 300)
            except (TypeError, ValueError):
                region_layers = 300
            if region_layers <= 0:
                return {"ok": False, "error": "Region layers must be positive."}

            if state.used_layers + region_layers > state.total_budget:
                msg = tr(self.lang, "region_budget_exceeded").format(
                    remaining=state.remaining_budget,
                    needed=region_layers,
                )
                self._log_line(msg)
                return {"ok": False, "error": msg}

            mask = mask_from_canvas_shapes(
                shapes,
                max(1, state.working_width),
                max(1, state.working_height),
                scale=1.0,
            )
            self.region_running = True
            self.region_stop_event.clear()
            output_dir = self.region_output_dir

        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})
        self._log_line("Region Paint: region pass starting...")
        threading.Thread(
            target=self._region_pass_worker,
            args=(output_dir, region_layers, mask),
            daemon=True,
        ).start()
        return {"ok": True}

    def region_stop(self) -> dict[str, Any]:
        with self._region_lock:
            was_running = bool(self.region_running)
            proc = self.region_proc
        self.region_stop_event.set()
        if proc is not None:
            self._terminate_process(proc)
        self._log_line("Region Paint: stop requested.")
        if was_running:
            self._emit("status", {"state": "stopping", "label": tr(self.lang, "stopping_generation")})
        else:
            self._emit("status", {"state": "stopped", "label": tr(self.lang, "stopped")})
        return {"ok": True}

    def _run_region_generator(self, cmd: list[Any], output_dir: Path) -> tuple[bool, str]:
        flags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        proc = self._popen_registered(
            [str(x) for x in cmd],
            cwd=str(output_dir),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            bufsize=1,
            text=True,
            encoding="utf-8",
            errors="replace",
            creationflags=flags,
            env=self._generator_env(),
        )
        if proc is None:
            return False, "Shutdown"
        with self._region_lock:
            self.region_proc = proc
        self._register_generator_proc(proc)
        out_queue: queue.Queue[str | None] = queue.Queue()

        def _reader():
            try:
                assert proc.stdout is not None
                for raw_line in proc.stdout:
                    self._record_detail(f"REGION RAW: {raw_line.rstrip()}")
                    out_queue.put(raw_line)
            finally:
                out_queue.put(None)

        reader = threading.Thread(target=_reader, daemon=True)
        reader.start()

        last_preview_sig: tuple[int, int] | None = None
        last_msg: str | None = None
        next_preview_scan = 0.0
        try:
            while proc.poll() is None:
                if self.shutdown_event.is_set() or self.region_stop_event.is_set():
                    self._terminate_process(proc)
                    return False, "Stopped"
                while True:
                    try:
                        raw = out_queue.get_nowait()
                    except queue.Empty:
                        break
                    if raw is None:
                        continue
                    friendly = self._friendly_generator_line(raw)
                    if friendly and friendly != last_msg:
                        last_msg = friendly
                        self._log_line(f"[Region] {friendly}")
                        if friendly.startswith("Generated layer "):
                            self._emit("progress", {"text": friendly})
                now = time.monotonic()
                if now >= next_preview_scan:
                    next_preview_scan = now + GENERATOR_PREVIEW_SCAN_SECONDS
                    preview_entries: list[tuple[tuple[int, int], Path]] = []
                    for candidate in output_dir.glob("_exe_preview*.png"):
                        try:
                            st = candidate.stat()
                        except OSError:
                            continue
                        preview_entries.append(((st.st_mtime_ns, st.st_size), candidate))
                    if preview_entries:
                        preview_entries.sort(key=lambda item: item[0], reverse=True)
                        sig, newest = preview_entries[0]
                        if sig != last_preview_sig:
                            enc = _encode_png_data_url(newest, max_dim=1024)
                            if enc:
                                last_preview_sig = sig
                                self._emit("region_preview", {"data_url": enc[0], "kind": "preview"})
                time.sleep(GENERATOR_POLL_SLEEP_SECONDS)
            reader.join(timeout=1)
        finally:
            if proc.poll() is None:
                self._terminate_process(proc)
            with self._region_lock:
                if self.region_proc is proc:
                    self.region_proc = None
            self._unregister_process(proc)
            self._unregister_generator_proc(proc)

        if proc.returncode != 0:
            return False, f"Generator exited with code {proc.returncode}"
        return True, ""

    def _emit_region_completion(
        self,
        ok: bool,
        *,
        error: str = "",
        preview_path: Path | None = None,
        heatmap_path: Path | None = None,
        is_first_pass: bool = False,
        added_layers: int = 0,
    ) -> None:
        preview_enc = _encode_png_data_url(preview_path, max_dim=1200) if preview_path else None
        heatmap_enc = _encode_png_data_url(heatmap_path, max_dim=1200) if heatmap_path else None
        state = self.region_get_state()
        if ok:
            if is_first_pass:
                self._log_line(
                    tr(self.lang, "region_first_pass_done").format(layers=state["used_layers"])
                )
            else:
                self._log_line(
                    tr(self.lang, "region_pass_done").format(
                        layers=added_layers,
                        remaining=state["remaining"],
                    )
                )
        self._emit(
            "region_done",
            {
                "ok": ok,
                "error": error,
                "state": state,
                "preview_data_url": preview_enc[0] if preview_enc else "",
                "heatmap_data_url": heatmap_enc[0] if heatmap_enc else "",
                "is_first_pass": is_first_pass,
            },
        )
        if ok:
            self._emit("status", {"state": "done", "label": tr(self.lang, "done")})
        elif error == "Stopped":
            self._emit("status", {"state": "stopped", "label": tr(self.lang, "stopped")})
        else:
            self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})

    def _region_first_pass_worker(
        self,
        image_path: Path,
        setting: dict[str, Any],
        first_layers: int,
        total_budget: int,
        output_dir: Path,
    ) -> None:
        completion: dict[str, Any] = {
            "ok": False,
            "error": "Region Paint first pass failed",
            "is_first_pass": True,
        }
        try:
            prep = prepare_first_pass(
                image_path=str(image_path),
                settings_path=str(setting["path"]),
                first_layers=first_layers,
                output_dir=str(output_dir),
                exe_path=str(resolve_generator_exe()),
                total_budget=total_budget,
                on_progress=lambda msg: self._log_line(f"[Region] {msg}"),
            )
            if "error" in prep:
                self._log_line(prep["error"])
                completion = {"ok": False, "error": prep["error"], "is_first_pass": True}
                return

            ok, err = self._run_region_generator(prep["cmd"], output_dir)
            if not ok:
                self._log_line(f"Region Paint first pass: {err}")
                completion = {"ok": False, "error": err, "is_first_pass": True}
                return

            result = finalize_first_pass(prep)
            if not result.get("ok"):
                err = str(result.get("error") or "Finalization failed")
                completion = {"ok": False, "error": err, "is_first_pass": True}
                return

            preview_path = Path(prep.get("preview_png") or "")
            heatmap_path = Path(result.get("checkpoint_heatmap") or "")
            base_json = Path(prep["base_json"])
            if base_json.exists() and not heatmap_path.is_file():
                try:
                    heatmap_path = base_json.parent / "heatmap.png"
                    from scripts.heatmap import generate_standalone_heatmap

                    generate_standalone_heatmap(base_json, heatmap_path)
                except Exception:
                    pass

            self.region_last_preview = preview_path if preview_path.is_file() else None
            self.region_last_heatmap = heatmap_path if heatmap_path.is_file() else None
            if base_json.is_file():
                with self.outputs_lock:
                    if base_json not in self.outputs:
                        self.outputs.append(base_json)
            completion = {
                "ok": True,
                "preview_path": self.region_last_preview,
                "heatmap_path": self.region_last_heatmap,
                "is_first_pass": True,
                "added_layers": int(result.get("layers") or 0),
            }
        except Exception as exc:
            self._log_line(f"Region Paint first pass error: {exc}")
            completion = {"ok": False, "error": str(exc), "is_first_pass": True}
        finally:
            with self._region_lock:
                self.region_running = False
            ok_flag = bool(completion.pop("ok", False))
            self._emit_region_completion(ok_flag, **completion)

    def _region_pass_worker(self, output_dir: Path, region_layers: int, mask: Image.Image) -> None:
        completion: dict[str, Any] = {
            "ok": False,
            "error": "Region Paint pass failed",
            "is_first_pass": False,
        }
        try:
            prep = prepare_region_pass(
                output_dir=str(output_dir),
                region_layers=region_layers,
                selection_mask=mask,
                exe_path=str(resolve_generator_exe()),
                on_progress=lambda msg: self._log_line(f"[Region] {msg}"),
            )
            if "error" in prep:
                self._log_line(prep["error"])
                completion = {"ok": False, "error": prep["error"], "is_first_pass": False}
                return

            ok, err = self._run_region_generator(prep["cmd"], output_dir)
            if not ok:
                self._log_line(f"Region Paint pass: {err}")
                completion = {"ok": False, "error": err, "is_first_pass": False}
                return

            result = finalize_region_pass(prep)
            if not result.get("ok"):
                err = str(result.get("error") or "Finalization failed")
                completion = {"ok": False, "error": err, "is_first_pass": False}
                return

            preview_path = Path(result.get("preview_png") or "")
            heatmap_path = Path(result.get("checkpoint_heatmap") or "")
            self.region_last_preview = preview_path if preview_path.is_file() else None
            self.region_last_heatmap = heatmap_path if heatmap_path.is_file() else None
            completion = {
                "ok": True,
                "preview_path": self.region_last_preview,
                "heatmap_path": self.region_last_heatmap,
                "is_first_pass": False,
                "added_layers": int(result.get("added_layers") if result.get("added_layers") is not None else region_layers),
            }
        except Exception as exc:
            self._log_line(f"Region Paint pass error: {exc}")
            completion = {"ok": False, "error": str(exc), "is_first_pass": False}
        finally:
            with self._region_lock:
                self.region_running = False
            ok_flag = bool(completion.pop("ok", False))
            self._emit_region_completion(ok_flag, **completion)

    def region_restore_checkpoint(self, index: int) -> dict[str, Any]:
        with self._region_lock:
            if self.region_running:
                return {"ok": False, "error": "Region Paint is currently running."}
            if not self.region_output_dir or not self.region_output_dir.exists():
                return {"ok": False, "error": tr(self.lang, "region_no_first_pass")}
            output_dir = self.region_output_dir
            self.region_running = True
        try:
            try:
                result = region_restore_checkpoint(output_dir, int(index))
            except Exception as exc:
                self._log_line(f"Region Paint: restore failed — {exc}")
                return {"ok": False, "error": str(exc)}
            if not result.get("ok"):
                return {"ok": False, "error": str(result.get("error") or "Restore failed")}

            preview_path = Path(result.get("preview_png") or "")
            heatmap_path = Path(result.get("heatmap_png") or "")
            self.region_last_preview = preview_path if preview_path.is_file() else None
            self.region_last_heatmap = heatmap_path if heatmap_path.is_file() else None
            preview_enc = _encode_png_data_url(self.region_last_preview, max_dim=1200)
            heatmap_enc = _encode_png_data_url(self.region_last_heatmap, max_dim=1200)
            ckpt = result.get("checkpoint") or {}
            self._log_line(
                f"Region Paint: restored to Pass {ckpt.get('pass_num', '?')} "
                f"(attempt {ckpt.get('attempt', '?')}) — {ckpt.get('layers', 0)} layers"
            )
            return {
                "ok": True,
                "state": self.region_get_state(),
                "preview_data_url": preview_enc[0] if preview_enc else "",
                "heatmap_data_url": heatmap_enc[0] if heatmap_enc else "",
                "checkpoint": ckpt,
            }
        finally:
            with self._region_lock:
                self.region_running = False

    def region_save_result_json(self, output_path: str | None = None) -> dict[str, Any]:
        if not self.region_output_dir or not self.region_output_dir.exists():
            return {"ok": False, "error": tr(self.lang, "region_no_first_pass")}
        default_name = (
            f"{self.region_image_path.stem}_region_paint.json"
            if self.region_image_path
            else "region_paint.json"
        )
        chosen = (output_path or "").strip() or self._file_dialog_save(
            str(self.region_output_dir),
            default_name,
            ("Geometry JSON (*.json)", "All files (*.*)"),
        )
        if not chosen:
            return {"ok": False, "cancelled": True}
        dest = Path(chosen)
        if dest.suffix.lower() != ".json":
            dest = dest.with_suffix(".json")
        res = region_finalize(self.region_output_dir, dest)
        if res.get("ok"):
            json_files_payload: list[dict[str, str]] | None = None
            with self.outputs_lock:
                if dest not in self.outputs:
                    self.outputs.append(dest)
                if dest not in self.json_files:
                    self.json_files.append(dest)
                    json_files_payload = [{"path": str(p), "name": p.name} for p in self.json_files]
            if json_files_payload is not None:
                self._emit("json_files_updated", {"json_files": json_files_payload})
            self._log_line(f"Region Paint: saved JSON to {dest}")
        return res

    def region_open_result_folder(self) -> dict[str, Any]:
        folder = self.region_output_dir or (DATA_ROOT / "runtime" / "region-painter")
        folder.mkdir(parents=True, exist_ok=True)
        os.startfile(folder)
        return {"ok": True, "path": str(folder)}
