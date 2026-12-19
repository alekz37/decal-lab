"""Static contract tests for release, packaging, environment, and pytest scripts."""

from __future__ import annotations

import configparser
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def _read(relative_path: str) -> str:
    return (ROOT / relative_path).read_text(encoding="utf-8")


class TestMakeReleaseScript:
    def test_includes_required_runtime_scripts_and_license(self):
        content = _read("scripts/make_release.ps1")
        for required in (
            '"scripts/__init__.py"',
            '"scripts/ensure_venv.bat"',
            '"scripts/heatmap.py"',
            '"LICENSE.custom-importer"',
        ):
            assert required in content, f"Missing {required} in make_release.ps1"

    def test_does_not_reference_nonexistent_readmes(self):
        content = _read("scripts/make_release.ps1")
        assert "README.zh-CN.md" not in content
        assert "README.ko-KR.md" not in content

    def test_rebuilds_and_syncs_turbo_engine_before_packaging(self):
        content = _read("scripts/make_release.ps1")
        cargo_pos = content.find("cargo build --release")
        assert cargo_pos != -1, "make_release.ps1 must run cargo build --release"
        exit_check_pos = content.find("$LASTEXITCODE -ne 0", cargo_pos)
        assert exit_check_pos != -1, "make_release.ps1 must check $LASTEXITCODE after cargo build"
        sync_pos = content.find("Copy-Item", cargo_pos)
        assert sync_pos != -1, "make_release.ps1 must copy built turbo exe into bin/"
        assert "forza-painter-engine.exe" in content
        assert "Copy-Item -LiteralPath $EngineTargetExe -Destination $BinEngineExe -Force" in content[cargo_pos:]
        compress_pos = content.find("Compress-Archive")
        assert compress_pos != -1
        assert cargo_pos < sync_pos < compress_pos


class TestMakeExeReleaseScript:
    def test_checks_exit_code_after_every_pip_install(self):
        content = _read("scripts/make_exe_release.ps1")
        install_matches = list(re.finditer(r"^\s*&\s+\$Python\s+-m\s+pip\s+install\b[^\n]*", content, re.MULTILINE))
        assert len(install_matches) == 3, f"Expected 3 pip install calls, found {len(install_matches)}"
        for match in install_matches:
            tail = content[match.end() : match.end() + 200]
            assert "$LASTEXITCODE -ne 0" in tail, (
                f"Missing $LASTEXITCODE check after: {match.group(0)}"
            )

    def test_rebuilds_and_syncs_turbo_engine_before_pyinstaller(self):
        content = _read("scripts/make_exe_release.ps1")
        cargo_pos = content.find("cargo build --release")
        assert cargo_pos != -1, "make_exe_release.ps1 must run cargo build --release"
        exit_check_pos = content.find("$LASTEXITCODE -ne 0", cargo_pos)
        assert exit_check_pos != -1, "make_exe_release.ps1 must check $LASTEXITCODE after cargo build"
        sync_pos = content.find("Copy-Item", cargo_pos)
        assert sync_pos != -1, "make_exe_release.ps1 must copy built turbo exe into bin/"
        assert "forza-painter-engine.exe" in content
        assert "Copy-Item -LiteralPath $EngineTargetExe -Destination $BinEngineExe -Force" in content[cargo_pos:]
        pyinstaller_pos = content.find("PyInstaller")
        assert pyinstaller_pos != -1
        assert cargo_pos < sync_pos < pyinstaller_pos


class TestEnvScripts:
    def test_ensure_venv_checks_all_core_imports(self):
        content = _read("scripts/ensure_venv.bat")
        assert "import psutil, win32api, PIL, webview" in content

    def test_check_environment_checks_all_core_imports(self):
        content = _read("check_environment.bat")
        assert "import sys, psutil, win32api, PIL, webview" in content


class TestPytestConfig:
    def test_no_global_deprecation_warning_ignore(self):
        cfg = configparser.ConfigParser()
        cfg.read(ROOT / "pytest.ini", encoding="utf-8")
        filterwarnings = cfg.get("pytest", "filterwarnings", fallback="")
        lines = [line.strip() for line in filterwarnings.splitlines() if line.strip()]
        assert "ignore::DeprecationWarning" not in lines
