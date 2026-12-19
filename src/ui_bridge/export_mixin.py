"""Full-shape FH6 Export & group locator mixin for LiquidGlassController."""

from __future__ import annotations

from datetime import datetime
import json
from pathlib import Path
import re
import threading
from typing import Any
import zipfile

from app_config import FULL_SHAPE_ROOT
from i18n import tr


def _app_helpers():
    import app as app_module

    return app_module


class ExportMixin:
    """Handles FH6 full-shape export, candidate validation, and diagnostic reports."""

    def _init_export_state(self) -> None:
        self.full_shape_last_output_dir: Path = FULL_SHAPE_ROOT
        self.full_shape_last_run_dir: Path | None = None
        self.full_shape_last_export_path: Path | None = None

    def _full_shape_run_dir(self, prefix: str, label: str) -> Path:
        timestamp = datetime.now().strftime("%Y%m%d-%H%M%S")
        safe_name = re.sub(r"[^A-Za-z0-9_.-]+", "-", str(label or "run")).strip("-") or "run"
        run_dir = FULL_SHAPE_ROOT / f"{prefix}-{safe_name}-{timestamp}"
        run_dir.mkdir(parents=True, exist_ok=True)
        return run_dir

    @staticmethod
    def _candidate_shape_count(candidate: dict[str, Any], shape_byte: int) -> int:
        counts = candidate.get("shape_id_counts_all") or {}
        return int(counts.get(str(shape_byte)) or counts.get(shape_byte) or 0)

    def _candidate_rejection(
        self,
        candidate: dict[str, Any],
        template_count: int,
        require_circle_template: bool,
    ) -> str:
        valid_ptrs = int(candidate.get("valid_ptrs") or 0)
        sample_ok = int(candidate.get("sample_ok_count") or 0)
        min_sample_ok = min(8, int(template_count))
        vector_count = candidate.get("vector_count")
        capacity_count = candidate.get("capacity_count")
        if candidate.get("vector_ok") is False:
            return "vector metadata invalid"
        if vector_count is not None and int(vector_count) != int(template_count):
            return f"vector_count={vector_count}"
        if capacity_count is not None and int(capacity_count) < int(template_count):
            return f"capacity_count={capacity_count}"
        if valid_ptrs < int(template_count):
            return f"valid_ptrs={valid_ptrs}"
        if sample_ok < min_sample_ok:
            return f"sample_ok={sample_ok}"
        if require_circle_template:
            min_circle_count = int(int(template_count) * 0.90)
            circle_count = self._candidate_shape_count(candidate, 102)
            if circle_count < min_circle_count:
                return f"circle_template_check={circle_count}/{template_count}"
        return ""

    def _locate_full_shape_group(
        self,
        pid: int,
        template_count: int,
        run_dir: Path,
        purpose: str,
    ) -> tuple[str, str, Path]:
        app_mod = _app_helpers()
        probe_report = run_dir / f"fallback-{purpose}-probe.json"
        cmd = [
            *app_mod.helper_command("fh6_typecode_probe"),
            "--pid",
            str(pid),
            "--count",
            str(template_count),
            "--max-seconds",
            "120",
            "--report-layers",
            "40",
            "--out-dir",
            run_dir,
        ]
        self._log_line(tr(self.lang, "full_shape_probe_wait"))
        code = self._run_helper_subprocess(cmd, timeout=180)
        if code != 0:
            raise RuntimeError("full-shape probe did not complete")
        probe_files = sorted(
            run_dir.glob(f"fh6-group{template_count}-probe-*.json"),
            key=lambda path: path.stat().st_mtime,
        )
        if not probe_files:
            raise RuntimeError("full-shape probe report was not created")
        if probe_report.exists():
            probe_report.unlink()
        probe_files[-1].replace(probe_report)
        probe = json.loads(probe_report.read_text(encoding="utf-8"))
        candidates = probe.get("candidates") or []
        if not candidates:
            raise RuntimeError("no matching loaded FH6 group was found")

        require_circle_template = str(purpose).startswith("import")
        rejected: list[str] = []
        selected = None
        strong_export_candidates = []
        for index, candidate in enumerate(candidates, start=1):
            group = candidate.get("group")
            table = candidate.get("table")
            rejection = self._candidate_rejection(candidate, template_count, require_circle_template)
            if group and table and not rejection and selected is None:
                selected = (
                    index,
                    group,
                    table,
                    int(candidate.get("valid_ptrs") or 0),
                    int(candidate.get("sample_ok_count") or 0),
                    self._candidate_shape_count(candidate, 102),
                )
            else:
                rejected.append(f"#{index}: {rejection or 'missing group/table'}")
            if not require_circle_template and group and table and not rejection:
                signature = (
                    tuple(sorted((candidate.get("shape_id_counts_sample") or {}).items())),
                    tuple(sorted((candidate.get("color_counts_sample") or {}).items())),
                )
                strong_export_candidates.append(
                    (index, candidate, signature, int(candidate.get("score") or 0))
                )

        if not require_circle_template and strong_export_candidates:
            best_score = max(score for _index, _candidate, _signature, score in strong_export_candidates)
            score_floor = best_score - max(10, int(best_score * 0.02))
            seen: dict[tuple, tuple[int, dict[str, Any]]] = {}
            for index, candidate, signature, score in strong_export_candidates:
                if score < score_floor:
                    continue
                previous = seen.get(signature)
                if previous:
                    prev_index, prev_candidate = previous
                    raise RuntimeError(
                        "export refused: duplicate full-strength editable-looking layer tables "
                        f"(#{prev_index} {prev_candidate.get('group')} and #{index} {candidate.get('group')})"
                    )
                seen[signature] = (index, candidate)

        if not selected:
            detail = "; ".join(rejected[:5]) if rejected else "no candidates"
            if require_circle_template:
                raise RuntimeError(tr(self.lang, "full_shape_fresh_template_required").format(detail=detail))
            raise RuntimeError(f"located group did not validate strongly enough ({detail})")

        index, group, table, valid_ptrs, sample_ok, circle_count = selected
        circle_suffix = f", circle_template={circle_count}/{template_count}" if require_circle_template else ""
        self._log_line(
            f"FH6 full-shape group located: candidate #{index}, group={group}, table={table}, "
            f"layers={template_count}, valid_ptrs={valid_ptrs}, sample_ok={sample_ok}{circle_suffix}"
        )
        return str(group), str(table), probe_report

    def start_full_shape_export(self, payload: dict[str, Any] | None = None) -> dict[str, Any]:
        payload = payload or {}
        raw_count = str(payload.get("layer_count") or "").strip()
        try:
            template_count = int(raw_count)
        except ValueError:
            template_count = 0
        if template_count <= 0:
            msg = tr(self.lang, "full_shape_count_required")
            self._log_line(msg)
            return {"ok": False, "error": msg, "missing_layer_count": True}

        pid_text = str(payload.get("pid_text") or self.selected_pid_label)
        pid = self._ensure_live_game_pid("fh6", pid_text)
        if not pid:
            return {"ok": False, "error": tr(self.lang, "no_game")}

        initial_dir = Path(self.full_shape_last_output_dir or FULL_SHAPE_ROOT)
        initial_dir.mkdir(parents=True, exist_ok=True)
        timestamp = datetime.now().strftime("%Y%m%d-%H%M%S")
        default_name = f"fh6-full-shape-export-{template_count}-{timestamp}.json"
        chosen = str(payload.get("output_path") or "").strip() or self._file_dialog_save(
            str(initial_dir),
            default_name,
            ("Full-shape JSON (*.json)", "All files (*.*)"),
        )
        if not chosen:
            return {"ok": False, "cancelled": True}

        output_path = Path(chosen)
        if output_path.suffix.lower() != ".json":
            output_path = output_path.with_suffix(".json")
        if not self._acquire_game_io():
            msg = "Another game memory operation is already running."
            self._log_line(msg)
            return {"ok": False, "error": msg}

        output_path.parent.mkdir(parents=True, exist_ok=True)
        self.full_shape_last_output_dir = output_path.parent

        self._emit("status", {"state": "running", "label": tr(self.lang, "running")})

        def _run_export_guarded():
            try:
                self._full_shape_export_worker(pid, template_count, output_path)
            finally:
                self._release_game_io()

        threading.Thread(
            target=_run_export_guarded,
            daemon=True,
        ).start()
        return {"ok": True, "path": str(output_path)}

    def _full_shape_export_worker(self, pid: int, template_count: int, output_path: Path) -> None:
        app_mod = _app_helpers()
        run_dir = self._full_shape_run_dir("export", output_path.stem)
        self.full_shape_last_run_dir = run_dir
        self.full_shape_last_output_dir = output_path.parent
        export_report = run_dir / "export-report.json"

        try:
            self._log_line(tr(self.lang, "full_shape_exporting"))
            group, table, probe_report = self._locate_full_shape_group(
                pid, template_count, run_dir, "export-template"
            )
            export_cmd = [
                *app_mod.helper_command("fh6_typecode_export"),
                "--pid",
                str(pid),
                "--group",
                str(group),
                "--table",
                str(table),
                "--count",
                str(template_count),
                "--out",
                output_path,
                "--report",
                export_report,
                "--probe-report",
                probe_report,
            ]
            code = self._run_helper_subprocess(export_cmd, timeout=360)
            if code != 0:
                prompt_detail = "export helper exited with an error"
                if export_report.exists():
                    try:
                        report = json.loads(export_report.read_text(encoding="utf-8"))
                        refusal = report.get("refusal_reason")
                        reasons = report.get("validation_reasons") or []
                        if refusal:
                            self._log_line(str(refusal))
                            prompt_detail = str(refusal)
                        if reasons:
                            self._log_line(
                                "Export validation: " + "; ".join(str(r) for r in reasons[:4])
                            )
                    except Exception:
                        pass
                self._emit(
                    "export_done",
                    {"ok": False, "error": prompt_detail, "run_dir": str(run_dir)},
                )
                self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})
                return

            report = json.loads(export_report.read_text(encoding="utf-8"))
            exported = int(report.get("exported_shape_count") or 0)
            failures = int(report.get("failure_count") or 0)
            if failures:
                self._log_line(f"Export warning: {failures} unreadable layer(s), see report.")
            self.full_shape_last_export_path = output_path
            self._log_line(
                tr(self.lang, "full_shape_export_done").format(count=exported, path=output_path)
            )
            self._emit(
                "export_done",
                {
                    "ok": True,
                    "count": exported,
                    "failures": failures,
                    "path": str(output_path),
                    "name": output_path.name,
                    "run_dir": str(run_dir),
                },
            )
            self._emit("status", {"state": "done", "label": tr(self.lang, "done")})
        except Exception as exc:
            self._log_line(f"{tr(self.lang, 'full_shape_failed')}: {exc}")
            self._emit(
                "export_done",
                {"ok": False, "error": str(exc), "run_dir": str(run_dir)},
            )
            self._emit("status", {"state": "failed", "label": tr(self.lang, "failed")})

    def open_full_shape_folder(self) -> dict[str, Any]:
        import os

        folder = self.full_shape_last_output_dir or FULL_SHAPE_ROOT
        folder.mkdir(parents=True, exist_ok=True)
        os.startfile(folder)
        return {"ok": True, "path": str(folder)}

    def export_full_shape_report(self, output_path: str | None = None) -> dict[str, Any]:
        report_dir = self.full_shape_last_run_dir
        if report_dir is None or not report_dir.exists() or not report_dir.is_dir():
            msg = tr(self.lang, "full_shape_no_report")
            self._log_line(msg)
            return {"ok": False, "error": msg}

        initial = f"forza-painter-fh6-full-shape-report-{datetime.now().strftime('%Y%m%d-%H%M%S')}.zip"
        output = (output_path or "").strip() or self._file_dialog_save(
            str(report_dir.parent),
            initial,
            ("ZIP archive (*.zip)", "All files (*.*)"),
        )
        if not output:
            return {"ok": False, "cancelled": True}

        output_path = Path(output)
        if output_path.suffix.lower() != ".zip":
            output_path = output_path.with_suffix(".zip")
        try:
            with zipfile.ZipFile(output_path, "w", zipfile.ZIP_DEFLATED) as archive:
                for path in sorted(report_dir.rglob("*")):
                    if path.is_file():
                        archive.write(path, path.relative_to(report_dir))
        except OSError as exc:
            msg = f"{tr(self.lang, 'full_shape_report_export_failed')}: {exc}"
            self._log_line(msg)
            return {"ok": False, "error": msg}

        self._log_line(tr(self.lang, "full_shape_report_exported").format(path=output_path))
        return {"ok": True, "path": str(output_path)}
