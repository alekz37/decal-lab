"""Unit and integration tests for 1-click GitHub self-update."""

from __future__ import annotations

import hashlib
import io
import json
import subprocess
import sys
import time
from pathlib import Path
import zipfile

import pytest

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

import self_updater as su  # noqa: E402
from ui_bridge.controller import LiquidGlassController  # noqa: E402


class _FakeHttpResponse:
    def __init__(self, data: bytes, url: str, headers: dict[str, str] | None = None) -> None:
        self._buf = io.BytesIO(data)
        self._url = url
        self.headers = headers or {"Content-Length": str(len(data))}

    def geturl(self) -> str:
        return self._url

    def read(self, n: int = -1) -> bytes:
        return self._buf.read(n)

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        return False


def test_trusted_github_url_allowlist():
    assert su.is_trusted_github_url("https://github.com/alekz37/forza-painter-fh6-enhanced/releases/latest")
    assert su.is_trusted_github_url("https://api.github.com/repos/alekz37/forza-painter-fh6-enhanced/releases/latest")
    assert su.is_trusted_github_url("https://objects.githubusercontent.com/github-production-release-asset/foo")
    assert su.is_trusted_github_url("https://release-assets.githubusercontent.com/some/asset.exe")
    assert su.is_trusted_github_url("https://raw.githubusercontent.com/alekz37/forza-painter-fh6-enhanced/main/src/version.py")

    assert not su.is_trusted_github_url("http://github.com/foo/bar")
    assert not su.is_trusted_github_url("https://evil.example.com/update.exe")
    assert not su.is_trusted_github_url("file:///C:/Windows/System32/calc.exe")
    assert not su.is_trusted_github_url("")


def test_detect_install_mode(tmp_path, monkeypatch):
    assert su.detect_install_mode(tmp_path, frozen=True) == "frozen_exe"
    assert su.detect_install_mode(tmp_path, frozen=False) == "portable_zip"

    (tmp_path / ".git").mkdir()
    monkeypatch.setattr(su.shutil, "which", lambda name: "C:\\Program Files\\Git\\cmd\\git.exe")
    assert su.detect_install_mode(tmp_path, frozen=False) == "git"

    monkeypatch.setattr(su.shutil, "which", lambda name: None)
    assert su.detect_install_mode(tmp_path, frozen=False) == "portable_zip"


def test_select_release_asset_by_mode():
    digest_hex = "a" * 64
    assets = [
        {
            "name": "forza-painter-fh6-v2.1.0.zip",
            "browser_download_url": "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/forza-painter-fh6-v2.1.0.zip",
            "size": 50000,
        },
        {
            "name": "forza-painter-fh6-enhanced-v2.1.0.exe",
            "browser_download_url": "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/forza-painter-fh6-enhanced-v2.1.0.exe",
            "size": 90000,
            "digest": f"sha256:{digest_hex}",
        },
        {
            "name": "forza-painter-fh6-enhanced-v2.1.0-onefile.zip",
            "browser_download_url": "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/onefile.zip",
            "size": 85000,
        },
        {
            "name": "evil.exe",
            "browser_download_url": "https://evil.example.com/evil.exe",
            "size": 100,
        },
    ]

    name, url, size, sha = su.select_release_asset(assets, "frozen_exe")
    assert name == "forza-painter-fh6-enhanced-v2.1.0.exe"
    assert url.endswith(".exe")
    assert size == 90000
    assert sha == digest_hex

    # Fallback to onefile zip when no standalone exe is present
    name_zip, url_zip, _sz, _sha = su.select_release_asset([assets[0], assets[2]], "frozen_exe")
    assert name_zip == "forza-painter-fh6-enhanced-v2.1.0-onefile.zip"
    assert url_zip.endswith("onefile.zip")

    pname, purl, psize, _ = su.select_release_asset(assets, "portable_zip", zipball_url="https://api.github.com/zipball")
    assert pname == "forza-painter-fh6-v2.1.0.zip"
    assert purl.endswith("v2.1.0.zip")
    assert psize == 50000

    assert su.select_release_asset(assets, "git") == ("", "", 0, "")


def test_check_github_update_api_and_raw_fallback(tmp_path, monkeypatch):
    api_payload = {
        "tag_name": "v2.5.0",
        "html_url": "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/tag/v2.5.0",
        "body": "## 2.5.0\n- Faster updates",
        "assets": [
            {
                "name": "forza-painter-fh6-enhanced-v2.5.0.exe",
                "browser_download_url": "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.5.0/app.exe",
                "size": 123456,
            }
        ],
    }

    monkeypatch.setattr(su, "_fetch_json", lambda url: api_payload)
    info = su.check_github_update(current_version="2.0.1", root=tmp_path, frozen=True)
    assert info.status == "available"
    assert info.latest == "2.5.0"
    assert info.can_auto_install is True
    assert info.install_mode == "frozen_exe"
    assert "Faster updates" in info.changelog

    # API error falls back to raw src/version.py + CHANGELOG.md
    monkeypatch.setattr(su, "_fetch_json", lambda url: (_ for _ in ()).throw(RuntimeError("rate limited")))
    import app as app_mod

    monkeypatch.setattr(
        app_mod,
        "fetch_text_url",
        lambda url: '__version__ = "2.6.0"\n' if "version.py" in url else "## v2.6.0\n- Fallback notes\n",
    )
    info_fb = su.check_github_update(current_version="2.0.1", root=tmp_path, frozen=False)
    assert info_fb.status == "available"
    assert info_fb.latest == "2.6.0"
    assert info_fb.source == "raw_fallback"
    assert info_fb.can_auto_install is True
    assert "Fallback notes" in info_fb.changelog


def test_download_update_asset_verifies_sha256_and_rejects_untrusted(tmp_path, monkeypatch):
    payload = b"MZ" + b"X" * 131070
    good_sha = hashlib.sha256(payload).hexdigest()
    progress_calls = []

    monkeypatch.setattr(
        su.urllib.request,
        "urlopen",
        lambda req, timeout=30: _FakeHttpResponse(
            payload, "https://objects.githubusercontent.com/asset/app.exe"
        ),
    )

    dest = tmp_path / "app.exe"
    out = su.download_update_asset(
        "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/app.exe",
        dest,
        expected_size=len(payload),
        expected_sha256=good_sha,
        on_progress=lambda d, t: progress_calls.append((d, t)),
    )
    assert out == dest
    assert dest.read_bytes() == payload
    assert progress_calls and progress_calls[-1] == (len(payload), len(payload))

    # Mismatch deletes partial file and leaves destination clean
    bad_dest = tmp_path / "bad.exe"
    with pytest.raises(ValueError, match="SHA-256"):
        su.download_update_asset(
            "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/app.exe",
            bad_dest,
            expected_sha256="0" * 64,
        )
    assert not bad_dest.exists()
    assert not (tmp_path / "bad.exe.part").exists()

    # Untrusted URL rejected before network
    with pytest.raises(ValueError, match="Untrusted"):
        su.download_update_asset("https://evil.example.com/app.exe", bad_dest)

    # Untrusted redirect rejected
    monkeypatch.setattr(
        su.urllib.request,
        "urlopen",
        lambda req, timeout=30: _FakeHttpResponse(payload, "https://evil.example.com/redirect.exe"),
    )
    with pytest.raises(ValueError, match="Untrusted redirect"):
        su.download_update_asset(
            "https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/app.exe",
            bad_dest,
        )


def test_verify_pe_executable_and_resolve_target_and_sanitize_env(tmp_path):
    valid_exe = tmp_path / "forza-painter-fh6-enhanced-v2.0.1.exe"
    valid_exe.write_bytes(b"MZ" + b"\x00" * 70000)
    su.verify_pe_executable(valid_exe)

    bad_exe = tmp_path / "not_exe.exe"
    bad_exe.write_bytes(b"<html>not an exe</html>" + b"\x00" * 70000)
    with pytest.raises(ValueError, match="MZ"):
        su.verify_pe_executable(bad_exe)

    target, remove_old = su.resolve_frozen_target_exe(valid_exe, "2.1.0")
    assert target.name == "forza-painter-fh6-enhanced-v2.1.0.exe"
    assert remove_old is True

    fixed_exe = tmp_path / "forza-painter.exe"
    fixed_target, fixed_remove = su.resolve_frozen_target_exe(fixed_exe, "2.1.0")
    assert fixed_target == fixed_exe
    assert fixed_remove is False

    cleaned = su.sanitized_relaunch_env({
        "PATH": r"C:\Temp\_MEI123;C:\Temp\_MEI123\bin;C:\Windows",
        "TCL_LIBRARY": r"C:\Temp\_MEI123\tcl",
        "TK_LIBRARY": r"C:\Python\tk",
        "_MEIPASS": r"C:\Temp\_MEI123",
        "_MEIPASS2": r"C:\Temp\_MEI456",
        "_PYI_APPLICATION_HOME_DIR": r"C:\Temp",
        "_PYI_PARENT_PROCESS_LEVEL": "1",
    })
    assert cleaned == {"PATH": r"C:\Windows", "TK_LIBRARY": r"C:\Python\tk"}


def test_safe_extract_zip_blocks_zip_slip_and_installs_frozen_and_portable(tmp_path, monkeypatch):
    evil_zip = tmp_path / "evil.zip"
    with zipfile.ZipFile(evil_zip, "w") as zf:
        zf.writestr("../../outside.txt", "pwned")
    with pytest.raises(ValueError, match="Unsafe zip"):
        su.safe_extract_zip(evil_zip, tmp_path / "extract_evil")

    # Frozen exe staging produces valid PowerShell swap + relaunch script
    exe_bytes = b"MZ" + b"\x90" * 70000
    monkeypatch.setattr(
        su,
        "download_update_asset",
        lambda url, dest, **kw: Path(dest).write_bytes(exe_bytes) and Path(dest) or Path(dest),
    )
    current_exe = tmp_path / "forza-painter-fh6-enhanced-v2.0.1.exe"
    current_exe.write_bytes(exe_bytes)
    info_frozen = su.UpdateInfo(
        status="available",
        current="2.0.1",
        latest="2.1.0",
        asset_name="forza-painter-fh6-enhanced-v2.1.0.exe",
        asset_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/app.exe",
        asset_sha256=hashlib.sha256(exe_bytes).hexdigest(),
        install_mode="frozen_exe",
        can_auto_install=True,
    )
    statuses = []
    script_frozen = su.install_and_restart(
        info_frozen,
        on_status=statuses.append,
        root=tmp_path,
        current_exe=current_exe,
        frozen=True,
        spawn_helper=False,
    )
    assert script_frozen.is_file()
    script_text = script_frozen.read_text(encoding="utf-8")
    assert "forza-painter-fh6-enhanced-v2.1.0.exe" in script_text
    assert "_MEIPASS" in script_text
    assert any(s["status"] == "restarting" for s in statuses)

    # Dirty git repo raises clear error
    git_root = tmp_path / "repo"
    git_root.mkdir()
    (git_root / ".git").mkdir()
    monkeypatch.setattr(
        su.subprocess,
        "run",
        lambda *a, **kw: subprocess.CompletedProcess(a[0], 0, stdout=" M src/app.py\n", stderr=""),
    )
    info_git = su.UpdateInfo(
        status="available",
        current="2.0.1",
        latest="2.1.0",
        install_mode="git",
        can_auto_install=True,
    )
    with pytest.raises(RuntimeError, match="uncommitted"):
        su.install_and_restart(info_git, root=git_root, frozen=False, spawn_helper=False)

    # Portable zip staging preserves runtime/image/out/webui-data
    good_zip_bytes = io.BytesIO()
    with zipfile.ZipFile(good_zip_bytes, "w") as zf:
        zf.writestr("repo-main/src/version.py", '__version__ = "2.1.0"\n')
    monkeypatch.setattr(
        su,
        "download_update_asset",
        lambda url, dest, **kw: (Path(dest).write_bytes(good_zip_bytes.getvalue()), Path(dest))[1],
    )
    info_zip = su.UpdateInfo(
        status="available",
        current="2.0.1",
        latest="2.1.0",
        asset_name="update.zip",
        asset_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.1.0/update.zip",
        asset_sha256=hashlib.sha256(good_zip_bytes.getvalue()).hexdigest(),
        install_mode="portable_zip",
        can_auto_install=True,
    )
    script_zip = su.install_and_restart(
        info_zip,
        root=tmp_path / "portable",
        frozen=False,
        spawn_helper=False,
    )
    zip_text = script_zip.read_text(encoding="utf-8")
    assert "'runtime'" in zip_text
    assert "'webui-data'" in zip_text


def test_controller_check_updates_force_and_busy_guard(monkeypatch):
    ctrl = LiquidGlassController()
    emitted = []
    monkeypatch.setattr(ctrl, "_emit", lambda ev, payload: emitted.append((ev, payload)))

    ctrl.generation_running = True
    ctrl.update_state = {"status": "available", "latest": "2.9.9", "can_auto_install": True}
    res_busy = ctrl.install_update()
    assert res_busy["ok"] is False
    assert "generation" in res_busy["error"].lower()
    ctrl.generation_running = False

    monkeypatch.setattr(
        su,
        "check_github_update",
        lambda current_version="2.0.1": su.UpdateInfo(
            status="available",
            current=current_version,
            latest="2.9.9",
            changelog="New features",
            install_mode="portable_zip",
            can_auto_install=True,
        ),
    )
    ctrl.update_check_started = True
    res_check = ctrl.check_updates(force=True)
    assert res_check["started"] is True
    deadline = time.monotonic() + 3.0
    while time.monotonic() < deadline and ctrl.update_state.get("status") != "available":
        time.sleep(0.02)
    assert ctrl.update_state["status"] == "available"
    assert ctrl.update_state["latest"] == "2.9.9"
    assert any(ev == "update_status" and p.get("status") == "checking" for ev, p in emitted)
    assert any(ev == "update_status" and p.get("status") == "available" for ev, p in emitted)


def test_frozen_updater_ps1_waits_on_bootloader_pid_and_retries_cleanup(tmp_path):
    ps1 = su.build_frozen_updater_ps1(
        pid=1111,
        bootloader_pid=2222,
        current_exe=tmp_path / "old.exe",
        staged_exe=tmp_path / "staged.exe",
        target_exe=tmp_path / "new.exe",
        remove_old_exe=True,
        work_dir=tmp_path,
        cleanup_dir=tmp_path / "stage",
        log_path=tmp_path / "runtime" / "last_update.log",
    )
    assert "$BootloaderPid = 2222" in ps1
    assert "$bootAlive" in ps1
    assert "$BackupExe = Join-Path $CleanupDir 'backup.exe'" in ps1
    assert "$TargetExe.bak" not in ps1
    assert "$TargetExe.new" not in ps1
    assert "Copy-Item -LiteralPath $StagedExe -Destination $TargetExe" in ps1
    assert "Remove-WithRetry $BackupExe" in ps1
    assert "Remove-WithRetry $CurrentExe" in ps1
    assert "Write-UpdateLog" in ps1


def test_frozen_updater_ps1_bom_non_ascii_and_execution(tmp_path, monkeypatch):
    if su.os.name != "nt":
        pytest.skip("Windows PowerShell test")

    app_dir = tmp_path / "caffè"
    app_dir.mkdir()
    cur_exe = app_dir / "forza-painter-fh6-enhanced-v2.0.2.exe"
    cur_exe.write_bytes(b"MZ" + b"\x00" * 70000)

    new_bytes = b"MZ" + b"\x90" * 70000
    monkeypatch.setattr(
        su,
        "download_update_asset",
        lambda url, dest, **kw: (Path(dest).write_bytes(new_bytes), Path(dest))[1],
    )
    info = su.UpdateInfo(
        status="available",
        current="2.0.2",
        latest="2.0.3",
        asset_name="forza-painter-fh6-enhanced-v2.0.3.exe",
        asset_url="https://github.com/alekz37/forza-painter-fh6-enhanced/releases/download/v2.0.3/app.exe",
        asset_sha256=hashlib.sha256(new_bytes).hexdigest(),
        install_mode="frozen_exe",
        can_auto_install=True,
    )
    monkeypatch.setattr(su.os, "getpid", lambda: 999999)
    data_root = tmp_path / "data"
    script_path = su.install_and_restart(
        info,
        root=app_dir,
        data_root=data_root,
        current_exe=cur_exe,
        frozen=True,
        spawn_helper=False,
    )
    raw = script_path.read_bytes()
    assert raw.startswith(b"\xef\xbb\xbf")

    # Replace Start-Process with a marker so PowerShell executes the real swap & logging without launching a dummy MZ.
    ps1_text = script_path.read_text(encoding="utf-8-sig").replace(
        "Start-Process -FilePath $TargetExe -WorkingDirectory $WorkDir",
        "Write-Output 'LAUNCHED_OK'",
    )
    script_path.write_text(ps1_text, encoding="utf-8-sig")

    proc = subprocess.run(
        [su._resolve_powershell_exe(), "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script_path)],
        capture_output=True,
        text=True,
        timeout=30,
    )
    assert proc.returncode == 0, proc.stderr
    assert "LAUNCHED_OK" in proc.stdout

    target_exe = app_dir / "forza-painter-fh6-enhanced-v2.0.3.exe"
    assert target_exe.is_file()
    assert target_exe.read_bytes() == new_bytes
    assert not cur_exe.exists()
    assert list(app_dir.iterdir()) == [target_exe]

    log_file = data_root / "runtime" / "last_update.log"
    assert log_file.is_file()
    log_text = log_file.read_text(encoding="utf-8-sig")
    assert "Swapped executable successfully" in log_text


def test_detect_bootloader_pid_ignores_access_denied(tmp_path, monkeypatch):
    import psutil

    monkeypatch.setattr(su.os, "getppid", lambda: 4321)
    monkeypatch.setattr(su.sys, "_MEIPASS", str(tmp_path / "_MEI"), raising=False)

    class _DeniedProc:
        def __init__(self, pid):
            pass

        def exe(self):
            raise psutil.AccessDenied(4321)

    monkeypatch.setattr(psutil, "Process", _DeniedProc)
    assert su._detect_pyinstaller_bootloader_pid(tmp_path / "app.exe", 9999, is_frozen=True) == 0


def test_spawn_detached_powershell_flags_and_path(tmp_path, monkeypatch):
    if su.os.name != "nt":
        pytest.skip("Windows creationflags test")

    captured = {}

    def _fake_popen(cmd, **kwargs):
        captured["cmd"] = cmd
        captured["kwargs"] = kwargs
        return None

    monkeypatch.setattr(su.subprocess, "Popen", _fake_popen)
    script = tmp_path / "apply_update.ps1"
    script.write_text("Write-Output ok", encoding="utf-8-sig")
    su._spawn_detached_powershell(script, tmp_path)

    flags = captured["kwargs"]["creationflags"]
    assert flags & su.subprocess.CREATE_NO_WINDOW
    assert flags & su.subprocess.CREATE_NEW_PROCESS_GROUP
    assert not (flags & su.subprocess.DETACHED_PROCESS)
    assert captured["cmd"][0].lower().endswith("powershell.exe")


def test_cleanup_stale_updates_respects_min_age_and_writable_check(tmp_path, monkeypatch):
    updates_dir = tmp_path / "runtime" / "updates"
    fresh = updates_dir / "stage-fresh"
    stale = updates_dir / "stage-stale"
    fresh.mkdir(parents=True)
    stale.mkdir(parents=True)
    old_ts = time.time() - 600
    su.os.utime(stale, (old_ts, old_ts))

    su.cleanup_stale_updates(root=tmp_path, min_age_seconds=120.0)
    assert fresh.exists()
    assert not stale.exists()

    def _deny_write(*_a, **_kw):
        raise PermissionError("access denied")

    monkeypatch.setattr(su.Path, "write_bytes", _deny_write)
    with pytest.raises(PermissionError, match="not writable"):
        su._check_directory_writable(tmp_path)


def test_safe_extract_zip_rejects_colon_and_oversized_archive(tmp_path):
    colon_zip = tmp_path / "colon.zip"
    with zipfile.ZipFile(colon_zip, "w") as zf:
        zf.writestr("C:evil.txt", "bad")
    with pytest.raises(ValueError, match="Unsafe zip path"):
        su.safe_extract_zip(colon_zip, tmp_path / "out_colon")

    big_zip = tmp_path / "big.zip"
    with zipfile.ZipFile(big_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("payload.bin", b"A" * 4096)
    with pytest.raises(ValueError, match="safety limit"):
        su.safe_extract_zip(big_zip, tmp_path / "out_big", max_total_bytes=1024)
