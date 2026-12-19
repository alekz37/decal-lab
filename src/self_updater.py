"""GitHub self-update check, verified download, atomic swap, and relaunch."""

from __future__ import annotations

from dataclasses import asdict, dataclass
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import time
from typing import Any, Callable
import urllib.error
import urllib.parse
import urllib.request
import zipfile

from app_config import (
    UPDATE_CHANGELOG_URL,
    UPDATE_CHECK_TIMEOUT_SECONDS,
    UPDATE_DOWNLOAD_TIMEOUT_SECONDS,
    UPDATE_LATEST_RELEASE_API_URL,
    UPDATE_RELEASE_URL,
    UPDATE_VERSION_URL,
)
from app_paths import DATA_ROOT, ROOT
from version import APP_DISPLAY_NAME, __version__


TRUSTED_UPDATE_HOSTS = frozenset({
    "github.com",
    "api.github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "codeload.github.com",
})

_VERSIONED_EXE_RE = re.compile(
    r"^(forza-painter-fh6-enhanced-v)\d+\.\d+(?:\.\d+)?(\.exe)$",
    re.IGNORECASE,
)

_SEMVER_RE = re.compile(r"^\d+\.\d+(?:\.\d+)?$")
_SAFE_ASSET_NAME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")
_DEFAULT_URLOPEN = urllib.request.urlopen

_PRESERVED_ROOT_ENTRIES = frozenset({
    "runtime",
    "image",
    "out",
    "webui-data",
    ".venv",
    ".git",
})


@dataclass
class UpdateInfo:
    status: str
    current: str
    latest: str = ""
    changelog: str = ""
    release_url: str = UPDATE_RELEASE_URL
    asset_name: str = ""
    asset_url: str = ""
    asset_size: int = 0
    asset_sha256: str = ""
    install_mode: str = "portable_zip"
    can_auto_install: bool = False
    source: str = ""
    error: str = ""

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


def _app_helpers():
    import app as app_module

    return app_module


def is_trusted_github_url(url: str) -> bool:
    parsed = urllib.parse.urlparse(str(url or "").strip())
    if parsed.scheme.lower() != "https" or not parsed.hostname:
        return False
    return parsed.hostname.lower() in TRUSTED_UPDATE_HOSTS


class TrustedGitHubRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Enforce ``is_trusted_github_url`` on every HTTP redirect hop."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not is_trusted_github_url(newurl):
            raise ValueError(f"Untrusted redirect target: {newurl}")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def open_trusted_github_url(request: urllib.request.Request, timeout: int):
    url = request.full_url if hasattr(request, "full_url") else str(request)
    if not is_trusted_github_url(url):
        raise ValueError(f"Untrusted update URL: {url}")
    if urllib.request.urlopen is not _DEFAULT_URLOPEN:
        return urllib.request.urlopen(request, timeout=timeout)
    opener = urllib.request.build_opener(TrustedGitHubRedirectHandler())
    return opener.open(request, timeout=timeout)


def _sanitize_asset_name(name: str, fallback: str) -> str:
    raw = str(name or "").strip()
    if not raw:
        return fallback
    if ".." in raw or "/" in raw or "\\" in raw or ":" in raw:
        raise ValueError(f"Unsafe update asset name: {name!r}")
    base = Path(raw).name
    if base != raw or not _SAFE_ASSET_NAME_RE.fullmatch(base):
        raise ValueError(f"Unsafe update asset name: {name!r}")
    return base


def detect_install_mode(root: Path = ROOT, frozen: bool | None = None) -> str:
    is_frozen = bool(getattr(sys, "frozen", False)) if frozen is None else bool(frozen)
    if is_frozen:
        return "frozen_exe"
    if (Path(root) / ".git").exists() and shutil.which("git"):
        return "git"
    return "portable_zip"


def _parse_sha256_digest(asset: dict[str, Any]) -> str:
    raw = str(asset.get("digest") or "").strip()
    if raw.lower().startswith("sha256:"):
        hex_part = raw.split(":", 1)[1].strip().lower()
        if re.fullmatch(r"[0-9a-f]{64}", hex_part):
            return hex_part
    return ""


def select_release_asset(
    assets: list[dict[str, Any]],
    install_mode: str,
    zipball_url: str = "",
) -> tuple[str, str, int, str]:
    if install_mode == "git":
        return "", "", 0, ""

    valid_assets: list[dict[str, Any]] = [
        a for a in (assets or [])
        if isinstance(a, dict) and is_trusted_github_url(str(a.get("browser_download_url") or ""))
    ]

    if install_mode == "frozen_exe":
        exe_assets = [a for a in valid_assets if str(a.get("name") or "").lower().endswith(".exe")]
        preferred_exe = [a for a in exe_assets if "forza-painter" in str(a.get("name") or "").lower()]
        chosen = (
            preferred_exe[0]
            if preferred_exe
            else (exe_assets[0] if exe_assets else None)
        )
        if chosen is None:
            onefile_zips = [
                a for a in valid_assets
                if str(a.get("name") or "").lower().endswith(".zip")
                and "onefile" in str(a.get("name") or "").lower()
            ]
            chosen = onefile_zips[0] if onefile_zips else None
        if chosen is not None:
            return (
                str(chosen.get("name") or ""),
                str(chosen.get("browser_download_url") or ""),
                int(chosen.get("size") or 0),
                _parse_sha256_digest(chosen),
            )
        return "", "", 0, ""

    zip_assets = [
        a for a in valid_assets
        if str(a.get("name") or "").lower().endswith(".zip")
        and "onefile" not in str(a.get("name") or "").lower()
    ]
    preferred_zip = [a for a in zip_assets if "forza-painter" in str(a.get("name") or "").lower()]
    chosen = preferred_zip[0] if preferred_zip else (zip_assets[0] if zip_assets else None)
    if chosen is not None:
        return (
            str(chosen.get("name") or ""),
            str(chosen.get("browser_download_url") or ""),
            int(chosen.get("size") or 0),
            _parse_sha256_digest(chosen),
        )
    if zipball_url and is_trusted_github_url(zipball_url):
        return "source.zip", zipball_url, 0, ""
    return "", "", 0, ""


def _fetch_json(url: str, timeout: int = UPDATE_CHECK_TIMEOUT_SECONDS) -> dict[str, Any]:
    if not is_trusted_github_url(url):
        raise ValueError(f"Untrusted update URL: {url}")
    request = urllib.request.Request(
        url,
        headers={
            "User-Agent": f"{APP_DISPLAY_NAME}/{__version__}",
            "Accept": "application/vnd.github+json",
        },
    )
    with open_trusted_github_url(request, timeout=timeout) as response:
        if not is_trusted_github_url(response.geturl()):
            raise ValueError(f"Untrusted redirect target: {response.geturl()}")
        payload = response.read(512 * 1024)
    return json.loads(payload.decode("utf-8", errors="replace"))


def _can_auto_install(status: str, install_mode: str, asset_url: str) -> bool:
    if status != "available":
        return False
    if install_mode == "git":
        return True
    return bool(asset_url and is_trusted_github_url(asset_url))


def check_github_update(
    current_version: str = __version__,
    root: Path = ROOT,
    frozen: bool | None = None,
) -> UpdateInfo:
    app_mod = _app_helpers()
    install_mode = detect_install_mode(root=root, frozen=frozen)

    release_err: Exception | None = None
    try:
        release = _fetch_json(UPDATE_LATEST_RELEASE_API_URL)
        tag = str(release.get("tag_name") or "").strip().lstrip("vV")
        if not tag:
            raise ValueError("GitHub release did not contain tag_name")
        html_url = str(release.get("html_url") or UPDATE_RELEASE_URL).strip()
        if not is_trusted_github_url(html_url):
            html_url = UPDATE_RELEASE_URL
        changelog = str(release.get("body") or "").strip()[:6000]
        assets = release.get("assets") or []
        zipball_url = str(release.get("zipball_url") or "").strip()
        asset_name, asset_url, asset_size, asset_sha256 = select_release_asset(
            assets, install_mode, zipball_url=zipball_url
        )
        is_newer = app_mod.version_key(tag) > app_mod.version_key(current_version)
        if not is_newer and install_mode == "git":
            # In git source mode, check if main branch version.py is ahead of the release tag.
            try:
                raw_ver = app_mod.parse_version_source(app_mod.fetch_text_url(UPDATE_VERSION_URL))
                if app_mod.version_key(raw_ver) > app_mod.version_key(current_version):
                    raw_cl = ""
                    try:
                        raw_cl = app_mod.extract_changelog_section(
                            app_mod.fetch_text_url(UPDATE_CHANGELOG_URL), raw_ver
                        )
                    except Exception:
                        raw_cl = changelog
                    return UpdateInfo(
                        status="available",
                        current=current_version,
                        latest=raw_ver,
                        changelog=raw_cl,
                        release_url=html_url,
                        install_mode=install_mode,
                        can_auto_install=True,
                        source="git_main",
                    )
            except Exception:
                pass

        if not changelog:
            try:
                changelog = app_mod.extract_changelog_section(
                    app_mod.fetch_text_url(UPDATE_CHANGELOG_URL), tag
                )
            except Exception:
                changelog = ""

        status = "available" if is_newer else "current"
        return UpdateInfo(
            status=status,
            current=current_version,
            latest=tag,
            changelog=changelog,
            release_url=html_url,
            asset_name=asset_name,
            asset_url=asset_url,
            asset_size=asset_size,
            asset_sha256=asset_sha256,
            install_mode=install_mode,
            can_auto_install=_can_auto_install(status, install_mode, asset_url),
            source="github_release",
        )
    except Exception as exc:
        release_err = exc

    try:
        version_source = app_mod.fetch_text_url(UPDATE_VERSION_URL)
        latest_version = app_mod.parse_version_source(version_source)
        changelog = ""
        try:
            changelog = app_mod.extract_changelog_section(
                app_mod.fetch_text_url(UPDATE_CHANGELOG_URL), latest_version
            )
        except Exception:
            changelog = ""
        status = (
            "available"
            if app_mod.version_key(latest_version) > app_mod.version_key(current_version)
            else "current"
        )
        zipball = (
            f"https://codeload.github.com/{UPDATE_LATEST_RELEASE_API_URL.split('/repos/')[1].split('/releases')[0]}/zip/refs/heads/main"
            if install_mode == "portable_zip"
            else ""
        )
        asset_name = "main.zip" if zipball else ""
        return UpdateInfo(
            status=status,
            current=current_version,
            latest=latest_version,
            changelog=changelog,
            release_url=UPDATE_RELEASE_URL,
            asset_name=asset_name,
            asset_url=zipball,
            install_mode=install_mode,
            can_auto_install=_can_auto_install(status, install_mode, zipball),
            source="raw_fallback",
        )
    except Exception as fallback_exc:
        return UpdateInfo(
            status="failed",
            current=current_version,
            release_url=UPDATE_RELEASE_URL,
            install_mode=install_mode,
            can_auto_install=False,
            error=str(release_err or fallback_exc),
        )


def download_update_asset(
    url: str,
    dest_path: Path,
    *,
    expected_size: int = 0,
    expected_sha256: str = "",
    require_sha256: bool = False,
    on_progress: Callable[[int, int], None] | None = None,
    timeout: int = UPDATE_DOWNLOAD_TIMEOUT_SECONDS,
) -> Path:
    if not is_trusted_github_url(url):
        raise ValueError(f"Untrusted update download URL: {url}")
    if require_sha256 and not expected_sha256:
        raise ValueError("Missing required SHA-256 digest for update download.")

    dest_path = Path(dest_path)
    dest_path.parent.mkdir(parents=True, exist_ok=True)
    part_path = dest_path.with_name(f"{dest_path.name}.part")
    if part_path.exists():
        part_path.unlink()

    request = urllib.request.Request(
        url,
        headers={
            "User-Agent": f"{APP_DISPLAY_NAME}/{__version__}",
            "Accept": "application/octet-stream,*/*",
        },
    )
    hasher = hashlib.sha256()
    downloaded = 0

    try:
        with open_trusted_github_url(request, timeout=timeout) as response:
            final_url = response.geturl()
            if final_url and not is_trusted_github_url(final_url):
                raise ValueError(f"Untrusted redirect target: {final_url}")
            header_len = response.headers.get("Content-Length")
            total_bytes = int(header_len) if header_len and str(header_len).isdigit() else int(expected_size or 0)
            with open(part_path, "wb") as out_fh:
                while True:
                    chunk = response.read(131072)
                    if not chunk:
                        break
                    out_fh.write(chunk)
                    hasher.update(chunk)
                    downloaded += len(chunk)
                    if on_progress is not None:
                        on_progress(downloaded, total_bytes)
    except Exception:
        part_path.unlink(missing_ok=True)
        raise

    if downloaded <= 0:
        part_path.unlink(missing_ok=True)
        raise ValueError("Downloaded update file was empty.")

    if expected_size and int(expected_size) > 0 and downloaded != int(expected_size):
        part_path.unlink(missing_ok=True)
        raise ValueError(
            f"Downloaded update size mismatch (expected {int(expected_size)} bytes, got {downloaded} bytes)."
        )

    if expected_sha256:
        actual = hasher.hexdigest().lower()
        if actual != expected_sha256.lower():
            part_path.unlink(missing_ok=True)
            raise ValueError(
                f"SHA-256 verification failed (expected {expected_sha256[:12]}..., got {actual[:12]}...)."
            )

    os.replace(part_path, dest_path)
    return dest_path


def verify_pe_executable(path: Path, min_bytes: int = 65536) -> None:
    path = Path(path)
    if not path.is_file():
        raise ValueError(f"Downloaded executable missing: {path}")
    size = path.stat().st_size
    if size < min_bytes:
        raise ValueError(f"Downloaded executable is unexpectedly small ({size} bytes).")
    with open(path, "rb") as fh:
        magic = fh.read(2)
    if magic != b"MZ":
        raise ValueError("Downloaded file is not a valid Windows executable (missing MZ header).")


def resolve_frozen_target_exe(current_exe: Path, latest_version: str) -> tuple[Path, bool]:
    current_exe = Path(current_exe)
    match = _VERSIONED_EXE_RE.match(current_exe.name)
    if match and latest_version:
        clean_ver = str(latest_version).strip().lstrip("vV")
        if not _SEMVER_RE.fullmatch(clean_ver):
            raise ValueError(f"Invalid update version string: {latest_version!r}")
        target = current_exe.with_name(f"{match.group(1)}{clean_ver}{match.group(2)}")
        remove_old = target.name.lower() != current_exe.name.lower()
        return target, remove_old
    return current_exe, False


def sanitized_relaunch_env(base_env: dict[str, str] | None = None) -> dict[str, str]:
    src = os.environ if base_env is None else base_env
    mei_roots: list[str] = []
    for mei_key in ("_MEIPASS", "_MEIPASS2"):
        for k, v in src.items():
            if k.upper() == mei_key and v:
                mei_roots.append(os.path.normcase(os.path.normpath(v)))

    def _is_inside_mei(path_str: str) -> bool:
        if not path_str or not mei_roots:
            return False
        norm = os.path.normcase(os.path.normpath(path_str))
        return any(norm == root or norm.startswith(root + os.sep) for root in mei_roots)

    cleaned: dict[str, str] = {}
    for key, value in src.items():
        upper = key.upper()
        if upper in ("_MEIPASS", "_MEIPASS2") or upper.startswith("_PYI_"):
            continue
        if upper in ("TCL_LIBRARY", "TK_LIBRARY") and _is_inside_mei(value):
            continue
        if upper == "PATH" and mei_roots:
            parts = [p for p in value.split(os.pathsep) if not _is_inside_mei(p)]
            cleaned[key] = os.pathsep.join(parts)
            continue
        cleaned[key] = value
    return cleaned


def safe_extract_zip(
    zip_path: Path,
    dest_dir: Path,
    *,
    max_total_bytes: int = 512 * 1024 * 1024,
) -> Path:
    zip_path = Path(zip_path)
    dest_dir = Path(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)
    dest_resolved = dest_dir.resolve()

    with zipfile.ZipFile(zip_path, "r") as zf:
        total_uncompressed = 0
        for member in zf.infolist():
            if ":" in member.filename or member.filename.startswith(("/", "\\")):
                raise ValueError(f"Unsafe zip path detected: {member.filename}")
            if stat.S_ISLNK(member.external_attr >> 16):
                raise ValueError(f"Unsafe zip symlink detected: {member.filename}")
            member_path = (dest_dir / member.filename).resolve()
            if member_path != dest_resolved and dest_resolved not in member_path.parents:
                raise ValueError(f"Unsafe zip path detected: {member.filename}")
            if member.is_dir():
                member_path.mkdir(parents=True, exist_ok=True)
                continue
            member_path.parent.mkdir(parents=True, exist_ok=True)
            with zf.open(member, "r") as src, open(member_path, "wb") as dst:
                while True:
                    chunk = src.read(65536)
                    if not chunk:
                        break
                    total_uncompressed += len(chunk)
                    if total_uncompressed > max_total_bytes:
                        raise ValueError(
                            f"Archive uncompressed size exceeds safety limit ({max_total_bytes} bytes)."
                        )
                    dst.write(chunk)

    entries = [p for p in dest_dir.iterdir() if not p.name.startswith("__MACOSX")]
    if len(entries) == 1 and entries[0].is_dir():
        return entries[0]
    return dest_dir


def _ps_quote(path_or_text: str | Path) -> str:
    return "'" + str(path_or_text).replace("'", "''") + "'"


def _resolve_powershell_exe() -> str:
    sys_ps = (
        Path(os.environ.get("SystemRoot", r"C:\Windows"))
        / "System32"
        / "WindowsPowerShell"
        / "v1.0"
        / "powershell.exe"
    )
    if sys_ps.is_file():
        return str(sys_ps)
    return shutil.which("powershell.exe") or "powershell.exe"


def _check_directory_writable(directory: Path) -> None:
    directory = Path(directory)
    probe = directory / f".fp-update-write-test-{os.getpid()}.tmp"
    try:
        probe.write_bytes(b"")
    except OSError as exc:
        raise PermissionError(
            f"Update directory is not writable: {directory}. "
            "Move the executable to a writable folder or run as administrator."
        ) from exc
    finally:
        try:
            probe.unlink(missing_ok=True)
        except OSError:
            pass


def _detect_pyinstaller_bootloader_pid(
    current_exe: Path,
    pid: int,
    is_frozen: bool | None = None,
) -> int:
    frozen_flag = getattr(sys, "frozen", False) if is_frozen is None else bool(is_frozen)
    if not frozen_flag:
        return 0
    try:
        ppid = int(os.getppid())
    except (AttributeError, OSError, ValueError):
        return 0
    if ppid <= 0 or ppid == int(pid):
        return 0
    try:
        import psutil

        parent_exe = psutil.Process(ppid).exe()
        if parent_exe and os.path.normcase(str(Path(parent_exe).resolve())) == os.path.normcase(
            str(current_exe.resolve())
        ):
            return ppid
    except ImportError:
        if hasattr(sys, "_MEIPASS"):
            return ppid
    except Exception:
        return 0
    return 0


def build_frozen_updater_ps1(
    pid: int,
    current_exe: Path,
    staged_exe: Path,
    target_exe: Path,
    remove_old_exe: bool,
    work_dir: Path,
    cleanup_dir: Path,
    bootloader_pid: int = 0,
    log_path: Path | None = None,
) -> str:
    remove_old_flag = "$true" if remove_old_exe else "$false"
    log_literal = _ps_quote(log_path) if log_path is not None else "''"
    return f"""$ErrorActionPreference = 'Stop'
$ParentPid = {int(pid)}
$BootloaderPid = {int(bootloader_pid)}
$CurrentExe = {_ps_quote(current_exe)}
$StagedExe = {_ps_quote(staged_exe)}
$TargetExe = {_ps_quote(target_exe)}
$RemoveOldExe = {remove_old_flag}
$WorkDir = {_ps_quote(work_dir)}
$CleanupDir = {_ps_quote(cleanup_dir)}
$LogPath = {log_literal}
$BackupExe = Join-Path $CleanupDir 'backup.exe'

function Write-UpdateLog($Message) {{
    if (-not $LogPath) {{
        return
    }}
    try {{
        $logParent = Split-Path -Parent $LogPath
        if ($logParent -and (-not (Test-Path -LiteralPath $logParent))) {{
            New-Item -ItemType Directory -Path $logParent -Force | Out-Null
        }}
        $stamp = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss')
        Add-Content -LiteralPath $LogPath -Value "[$stamp] $Message" -Encoding UTF8 -ErrorAction SilentlyContinue
    }} catch {{}}
}}

function Remove-WithRetry($Path, [switch]$Recurse) {{
    for ($i = 0; $i -lt 10; $i++) {{
        if (-not (Test-Path -LiteralPath $Path)) {{
            return
        }}
        try {{
            if ($Recurse) {{
                Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction Stop
            }} else {{
                Remove-Item -LiteralPath $Path -Force -ErrorAction Stop
            }}
            return
        }} catch {{
            Start-Sleep -Milliseconds 250
        }}
    }}
}}

try {{
    Write-UpdateLog "Starting frozen update: pid=$ParentPid bootloader=$BootloaderPid current=$CurrentExe target=$TargetExe"

    $deadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $deadline) {{
        $childAlive = Get-Process -Id $ParentPid -ErrorAction SilentlyContinue
        $bootAlive = ($BootloaderPid -gt 0) -and (Get-Process -Id $BootloaderPid -ErrorAction SilentlyContinue)
        if ((-not $childAlive) -and (-not $bootAlive)) {{
            break
        }}
        Start-Sleep -Milliseconds 150
    }}
    Start-Sleep -Milliseconds 300

    $swapped = $false
    $attempt = 0
    $lastSwapError = ''
    $swapDeadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $swapDeadline) {{
        $attempt++
        try {{
            if (Test-Path -LiteralPath $BackupExe) {{
                Remove-Item -LiteralPath $BackupExe -Force -ErrorAction Stop
            }}
            if (Test-Path -LiteralPath $TargetExe) {{
                Move-Item -LiteralPath $TargetExe -Destination $BackupExe -Force -ErrorAction Stop
            }}
            Copy-Item -LiteralPath $StagedExe -Destination $TargetExe -Force -ErrorAction Stop
            $swapped = $true
            break
        }} catch {{
            $lastSwapError = $_.Exception.Message
            if ($attempt -eq 1) {{
                Write-UpdateLog "Swap retry ($attempt): $lastSwapError"
            }}
            if ((-not (Test-Path -LiteralPath $TargetExe)) -and (Test-Path -LiteralPath $BackupExe)) {{
                try {{ Move-Item -LiteralPath $BackupExe -Destination $TargetExe -Force -ErrorAction SilentlyContinue }} catch {{}}
            }}
            Start-Sleep -Milliseconds 250
        }}
    }}

    if (-not $swapped) {{
        throw "Failed to replace executable at $TargetExe ($lastSwapError)"
    }}

    Write-UpdateLog "Swapped executable successfully to $TargetExe"

    Remove-WithRetry $BackupExe
    if ($RemoveOldExe -and ($CurrentExe -ne $TargetExe)) {{
        Remove-WithRetry $CurrentExe
    }}

    Remove-Item Env:_MEIPASS -ErrorAction SilentlyContinue
    Remove-Item Env:_MEIPASS2 -ErrorAction SilentlyContinue
    Get-ChildItem Env:_PYI_* -ErrorAction SilentlyContinue | Remove-Item -ErrorAction SilentlyContinue

    Write-UpdateLog "Launching $TargetExe"
    Start-Process -FilePath $TargetExe -WorkingDirectory $WorkDir
    Write-UpdateLog "Launched $TargetExe"

    Start-Sleep -Milliseconds 500
    Remove-WithRetry $CleanupDir -Recurse
}} catch {{
    Write-UpdateLog "ERROR: $($_.Exception.Message)"
    throw
}}
"""


def build_source_relaunch_ps1(
    pid: int,
    python_exe: Path,
    app_py: Path,
    work_dir: Path,
    staged_dir: Path | None = None,
    cleanup_dir: Path | None = None,
    log_path: Path | None = None,
) -> str:
    staged_literal = _ps_quote(staged_dir) if staged_dir is not None else "''"
    cleanup_literal = _ps_quote(cleanup_dir) if cleanup_dir is not None else "''"
    log_literal = _ps_quote(log_path) if log_path is not None else "''"
    preserved_ps = ", ".join(_ps_quote(name) for name in sorted(_PRESERVED_ROOT_ENTRIES))
    return f"""$ErrorActionPreference = 'Stop'
$ParentPid = {int(pid)}
$PythonExe = {_ps_quote(python_exe)}
$AppPy = {_ps_quote(app_py)}
$WorkDir = {_ps_quote(work_dir)}
$StagedDir = {staged_literal}
$CleanupDir = {cleanup_literal}
$LogPath = {log_literal}
$Preserved = @({preserved_ps})

function Write-UpdateLog($Message) {{
    if (-not $LogPath) {{
        return
    }}
    try {{
        $logParent = Split-Path -Parent $LogPath
        if ($logParent -and (-not (Test-Path -LiteralPath $logParent))) {{
            New-Item -ItemType Directory -Path $logParent -Force | Out-Null
        }}
        $stamp = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss')
        Add-Content -LiteralPath $LogPath -Value "[$stamp] $Message" -Encoding UTF8 -ErrorAction SilentlyContinue
    }} catch {{}}
}}

try {{
    Write-UpdateLog "Starting source relaunch: pid=$ParentPid work=$WorkDir"

    $deadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $deadline) {{
        if (-not (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue)) {{
            break
        }}
        Start-Sleep -Milliseconds 150
    }}
    Start-Sleep -Milliseconds 250

    if ($StagedDir -and (Test-Path -LiteralPath $StagedDir)) {{
        Get-ChildItem -LiteralPath $StagedDir -Force | ForEach-Object {{
            if ($Preserved -contains $_.Name.ToLowerInvariant()) {{
                return
            }}
            $dest = Join-Path $WorkDir $_.Name
            if ($_.PSIsContainer) {{
                if ($_.Name -ieq 'config') {{
                    $srcTurbo = Join-Path $_.FullName 'settings\\turbo'
                    if (Test-Path -LiteralPath $srcTurbo) {{
                        $dstTurbo = Join-Path $WorkDir 'config\\settings\\turbo'
                        New-Item -ItemType Directory -Path $dstTurbo -Force | Out-Null
                        Copy-Item -Path (Join-Path $srcTurbo '*') -Destination $dstTurbo -Recurse -Force
                    }}
                }} else {{
                    Copy-Item -LiteralPath $_.FullName -Destination $WorkDir -Recurse -Force
                }}
            }} else {{
                Copy-Item -LiteralPath $_.FullName -Destination $dest -Force
            }}
        }}
    }}

    Remove-Item Env:_MEIPASS -ErrorAction SilentlyContinue
    Remove-Item Env:_MEIPASS2 -ErrorAction SilentlyContinue
    Get-ChildItem Env:_PYI_* -ErrorAction SilentlyContinue | Remove-Item -ErrorAction SilentlyContinue

    $argLine = '"' + $AppPy + '"'
    Write-UpdateLog "Launching $PythonExe $argLine"
    Start-Process -FilePath $PythonExe -ArgumentList $argLine -WorkingDirectory $WorkDir
    Write-UpdateLog "Launched source app"

    if ($CleanupDir -and (Test-Path -LiteralPath $CleanupDir)) {{
        Start-Sleep -Milliseconds 500
        Remove-Item -LiteralPath $CleanupDir -Recurse -Force -ErrorAction SilentlyContinue
    }}
}} catch {{
    Write-UpdateLog "ERROR: $($_.Exception.Message)"
    throw
}}
"""


def _spawn_detached_powershell(script_path: Path, work_dir: Path) -> None:
    creationflags = 0
    if os.name == "nt":
        creationflags = (
            getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)
            | getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x00000200)
        )
    cmd = [
        _resolve_powershell_exe(),
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
        str(script_path),
    ]
    subprocess.Popen(
        cmd,
        cwd=str(work_dir),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        close_fds=True,
        creationflags=creationflags,
        env=sanitized_relaunch_env(),
    )


def _git_pull_fast_forward(root: Path) -> None:
    status_proc = subprocess.run(
        ["git", "status", "--porcelain"],
        cwd=str(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=15,
    )
    if status_proc.returncode != 0:
        raise RuntimeError(status_proc.stderr.strip() or "git status failed")
    if status_proc.stdout.strip():
        raise RuntimeError(
            "Local git repository has uncommitted changes. Commit or stash them before auto-updating."
        )

    fetch_proc = subprocess.run(
        ["git", "fetch", "origin"],
        cwd=str(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=60,
    )
    if fetch_proc.returncode != 0:
        raise RuntimeError(fetch_proc.stderr.strip() or "git fetch failed")

    pull_proc = subprocess.run(
        ["git", "pull", "--ff-only"],
        cwd=str(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=60,
    )
    if pull_proc.returncode != 0:
        raise RuntimeError(pull_proc.stderr.strip() or "git pull --ff-only failed")


def cleanup_stale_updates(root: Path = DATA_ROOT, min_age_seconds: float = 120.0) -> None:
    updates_dir = Path(root) / "runtime" / "updates"
    if not updates_dir.is_dir():
        return
    cutoff = time.time() - max(0.0, float(min_age_seconds))
    for entry in updates_dir.iterdir():
        try:
            if min_age_seconds > 0 and entry.stat().st_mtime > cutoff:
                continue
            if entry.is_dir():
                shutil.rmtree(entry, ignore_errors=True)
            else:
                entry.unlink(missing_ok=True)
        except OSError:
            pass


def install_and_restart(
    info: UpdateInfo,
    *,
    on_status: Callable[[dict[str, Any]], None] | None = None,
    root: Path = ROOT,
    data_root: Path | None = None,
    current_exe: Path | None = None,
    frozen: bool | None = None,
    spawn_helper: bool = True,
) -> Path:
    root = Path(root)
    mode = info.install_mode or detect_install_mode(root=root, frozen=frozen)
    stage_base = Path(data_root) if data_root is not None else (DATA_ROOT if root == ROOT else root)
    stage_dir = stage_base / "runtime" / "updates" / f"stage-{int(time.time())}"
    stage_dir.mkdir(parents=True, exist_ok=True)
    log_path = stage_base / "runtime" / "last_update.log"
    pid = os.getpid()

    def _emit(payload: dict[str, Any]) -> None:
        if on_status is not None:
            on_status(payload)

    last_emit = [0.0]

    def _progress_cb(downloaded: int, total: int) -> None:
        now = time.monotonic()
        if now - last_emit[0] < 0.08 and (total <= 0 or downloaded < total):
            return
        last_emit[0] = now
        pct = (downloaded / total) * 100.0 if total > 0 else 0.0
        _emit({
            "status": "downloading",
            "percent": min(100.0, max(0.0, pct)),
            "downloaded": downloaded,
            "total": total,
        })

    if mode == "frozen_exe":
        if not info.asset_url:
            raise ValueError("No downloadable Windows EXE asset found on the latest GitHub release.")
        _emit({"status": "downloading", "percent": 0.0, "downloaded": 0, "total": info.asset_size})
        dl_name = _sanitize_asset_name(info.asset_name, "update.exe")
        dl_path = stage_dir / dl_name
        download_update_asset(
            info.asset_url,
            dl_path,
            expected_size=info.asset_size,
            expected_sha256=info.asset_sha256,
            require_sha256=True,
            on_progress=_progress_cb,
        )
        _emit({"status": "installing", "percent": 100.0})

        staged_exe = dl_path
        if dl_path.suffix.lower() == ".zip":
            extract_root = safe_extract_zip(dl_path, stage_dir / "extracted")
            exes = sorted(extract_root.rglob("*.exe"))
            if not exes:
                raise ValueError("Downloaded release archive did not contain an .exe file.")
            staged_exe = exes[0]

        verify_pe_executable(staged_exe)
        active_exe = Path(current_exe) if current_exe is not None else Path(sys.executable).resolve()
        _check_directory_writable(active_exe.parent)
        target_exe, remove_old = resolve_frozen_target_exe(active_exe, info.latest)
        bootloader_pid = _detect_pyinstaller_bootloader_pid(active_exe, pid, is_frozen=frozen)
        script_path = stage_dir / "apply_update.ps1"
        script_path.write_text(
            build_frozen_updater_ps1(
                pid=pid,
                current_exe=active_exe,
                staged_exe=staged_exe,
                target_exe=target_exe,
                remove_old_exe=remove_old,
                work_dir=active_exe.parent,
                cleanup_dir=stage_dir,
                bootloader_pid=bootloader_pid,
                log_path=log_path,
            ),
            encoding="utf-8-sig",
        )
        if spawn_helper:
            _spawn_detached_powershell(script_path, stage_dir)
        _emit({"status": "restarting", "percent": 100.0})
        return script_path

    if mode == "git":
        _emit({"status": "installing", "percent": 25.0})
        _git_pull_fast_forward(root)
        script_path = stage_dir / "relaunch_app.ps1"
        script_path.write_text(
            build_source_relaunch_ps1(
                pid=pid,
                python_exe=Path(sys.executable),
                app_py=root / "src" / "app.py",
                work_dir=root,
                staged_dir=None,
                cleanup_dir=stage_dir,
                log_path=log_path,
            ),
            encoding="utf-8-sig",
        )
        if spawn_helper:
            _spawn_detached_powershell(script_path, root)
        _emit({"status": "restarting", "percent": 100.0})
        return script_path

    # portable_zip
    if not info.asset_url:
        raise ValueError("No downloadable archive found for portable update.")
    root.mkdir(parents=True, exist_ok=True)
    _check_directory_writable(root)
    _emit({"status": "downloading", "percent": 0.0, "downloaded": 0, "total": info.asset_size})
    zip_path = stage_dir / _sanitize_asset_name(info.asset_name, "update.zip")
    download_update_asset(
        info.asset_url,
        zip_path,
        expected_size=info.asset_size,
        expected_sha256=info.asset_sha256,
        require_sha256=(info.asset_name != "source.zip"),
        on_progress=_progress_cb,
    )
    _emit({"status": "installing", "percent": 100.0})
    extracted_root = safe_extract_zip(zip_path, stage_dir / "extracted")
    script_path = stage_dir / "apply_update.ps1"
    script_path.write_text(
        build_source_relaunch_ps1(
            pid=pid,
            python_exe=Path(sys.executable),
            app_py=root / "src" / "app.py",
            work_dir=root,
            staged_dir=extracted_root,
            cleanup_dir=stage_dir,
            log_path=log_path,
        ),
        encoding="utf-8-sig",
    )
    if spawn_helper:
        _spawn_detached_powershell(script_path, root)
    _emit({"status": "restarting", "percent": 100.0})
    return script_path
