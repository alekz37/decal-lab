from __future__ import annotations

import filecmp
import os
import re
import shutil
import threading
from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable

from app_config import GENERATED_OUTPUT_DIR
from app_paths import DATA_ROOT, RESOURCE_ROOT
from geometry_json import drawable_shape_count
from utils import PreprocessError


# ---------------------------------------------------------------------------
# Paths
# ---------------------------------------------------------------------------

BUNDLED_SETTINGS_DIR = RESOURCE_ROOT / "config" / "settings"
BUNDLED_TURBO_SETTINGS_DIR = BUNDLED_SETTINGS_DIR / "turbo"
USER_SETTINGS_DIR = DATA_ROOT / "config" / "settings"
SETTINGS_DIR = BUNDLED_SETTINGS_DIR
BUNDLED_LEGACY_PRESET_FILENAMES: frozenset[str] = frozenset({
    "0. especially nutritious.ini",
    "a. keemstar fast - extremely fast.ini",
    "b. fast - get'er'done.ini",
    "c. balanced - good quality and speed.ini",
    "d. slow - conserve shapes.ini",
    "e. super slow - best quality.ini",
    "f. i hate my gpu.ini",
})
GENERATOR_EXE = RESOURCE_ROOT / "bin" / "forza-painter-geometrize-go.exe"
TURBO_GENERATOR_EXE = RESOURCE_ROOT / "bin" / "forza-painter-turbo.exe"
GENERATOR_ENGINE_TURBO = "turbo"
GENERATOR_ENGINE_LEGACY = "legacy"
SUPPORTED_GENERATOR_ENGINES: tuple[str, ...] = (
    GENERATOR_ENGINE_TURBO,
    GENERATOR_ENGINE_LEGACY,
)
PREVIEW_DIR = DATA_ROOT / "runtime" / "previews"
CUSTOM_SETTINGS_DIR = DATA_ROOT / "runtime" / "custom-settings"

GENERATOR_PREVIEW_SCAN_SECONDS = 0.5
GENERATOR_JSON_SCAN_SECONDS = 2.0
GENERATOR_POLL_SLEEP_SECONDS = 0.05


# ---------------------------------------------------------------------------
# Setting keys
# ---------------------------------------------------------------------------

SETTING_KEYS: tuple[str, ...] = (
    "maxPreviewSize",
    "maxResolution",
    "maxThreads",
    "mutatedSamples",
    "enableProgressiveSampling",
    "progressiveSamplingStart",
    "progressiveSamplingEnd",
    "progressiveSamplingTransition",
    "progressiveSamplingCurve",
    "errorGridSize",
    "forceOpaqueShapes",
    "posterizeLevels",
    "previewEvery",
    "randomSamples",
    "preprocessMode",
    "shapeMode",
    "batchK",
    "perceptualWeight",
    "enableGradients",
    "enableSkew",
    "prunePasses",
    "postPolish",
    "subjectFocusEnabled",
    "subjectDetailMode",
    "subjectDetail",
    "bgDetail",
    "saveAt",
    "saveEvery",
    "stopAt",
)

_GENERATOR_ENV_KEEP = {
    "ALLUSERSPROFILE",
    "APPDATA",
    "COMMONPROGRAMFILES",
    "COMMONPROGRAMFILES(X86)",
    "COMMONPROGRAMW6432",
    "COMSPEC",
    "DRIVERDATA",
    "HOMEDRIVE",
    "HOMEPATH",
    "LOCALAPPDATA",
    "NUMBER_OF_PROCESSORS",
    "OS",
    "PATH",
    "PATHEXT",
    "PROCESSOR_ARCHITECTURE",
    "PROCESSOR_IDENTIFIER",
    "PROCESSOR_LEVEL",
    "PROCESSOR_REVISION",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "PROGRAMW6432",
    "PUBLIC",
    "SYSTEMDRIVE",
    "SYSTEMROOT",
    "TEMP",
    "TMP",
    "USERDOMAIN",
    "USERNAME",
    "USERPROFILE",
    "WINDIR",
}

_GENERATOR_ENV_DROP_PREFIXES = (
    "CONDA",
    "CUDA_VISIBLE_DEVICES",
    "OCL_ICD",
    "OPENCL",
    "PYTHON",
    "PYENV",
    "VIRTUAL_ENV",
    "VK_",
    "VULKAN",
)

_PATH_DROP_FRAGMENTS = (
    "\\.venv",
    "/.venv",
    "\\venv\\",
    "/venv/",
    "anaconda",
    "conda",
    "miniconda",
    "python",
    "stable-diffusion",
    "webui",
)


def _filtered_path(value):
    kept = []
    seen = set()
    for entry in str(value or "").split(os.pathsep):
        item = entry.strip()
        if not item:
            continue
        lowered = item.lower()
        if any(fragment in lowered for fragment in _PATH_DROP_FRAGMENTS):
            continue
        key = lowered.rstrip("\\/")
        if key in seen:
            continue
        seen.add(key)
        kept.append(item)
    return os.pathsep.join(kept)


def build_generator_env(extra_env: dict[str, str] | None = None):
    """Build the sanitized generator environment.

    *extra_env* is applied after sanitizing, so deliberate overrides such as the
    GPU device ordinals from :mod:`gpu_devices` survive the drop list.
    """
    env = {}
    for key, value in os.environ.items():
        upper = key.upper()
        if upper not in _GENERATOR_ENV_KEEP:
            continue
        if upper == "PATH":
            env[key] = _filtered_path(value)
        else:
            env[key] = value
    for key in list(env):
        upper = key.upper()
        if any(upper.startswith(prefix) for prefix in _GENERATOR_ENV_DROP_PREFIXES):
            env.pop(key, None)
    for key, value in (extra_env or {}).items():
        env[str(key)] = str(value)
    env["FORZA_PAINTER_GENERATOR_SANITIZED_ENV"] = "1"
    return env


# ---------------------------------------------------------------------------
# Data classes
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class SettingProfile:
    """Represents a single settings preset (bundled or user).

    Supports both attribute access (``.path``) and dict-style access
    (``setting['path']``) for backward compatibility with legacy UI code.
    """

    index: int
    source: str
    path: Path
    label: str
    description: str = ""
    values: dict[str, str] = field(default_factory=dict)

    def __getitem__(self, key: str):
        # AttributeError → KeyError for dict-style backward compat.
        try:
            return getattr(self, key)
        except AttributeError as exc:
            raise KeyError(key) from exc

    def get(self, key: str, default=None):
        return getattr(self, key, default)

    def __contains__(self, key: str) -> bool:
        return hasattr(self, key)


# ---------------------------------------------------------------------------
# Settings parsing
# ---------------------------------------------------------------------------

def setting_description(path: Path) -> str:
    try:
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.lower().startswith("description"):
                return line.split("=", 1)[1].strip()
    except OSError:
        pass
    return ""


def parse_settings(path: Path) -> dict[str, str]:
    values: dict[str, str] = {}
    try:
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            values[key.strip()] = value.strip()
    except OSError:
        pass
    return values


def merged_settings_values(
    base_setting: SettingProfile, custom_values: dict[str, str]
) -> dict[str, str]:
    values = dict(parse_settings(base_setting.path))
    base_random = str(values.get("randomSamples", "")).strip()
    for key, value in custom_values.items():
        value = str(value).strip()
        if value:
            values[key] = value
    custom_random = str(custom_values.get("randomSamples", "")).strip()
    if (
        custom_random
        and custom_random != base_random
        and "enableProgressiveSampling" not in custom_values
    ):
        values["enableProgressiveSampling"] = "false"
    return values


# ---------------------------------------------------------------------------
# Profile discovery
# ---------------------------------------------------------------------------

def _settings_paths(engine: str | None = None) -> Iterable[tuple[str, Path]]:
    seen: set[str] = set()
    norm_engine = str(engine or "").strip().lower()
    use_turbo = norm_engine == GENERATOR_ENGINE_TURBO and BUNDLED_TURBO_SETTINGS_DIR.exists()
    turbo_bundled: list[Path] = []
    if use_turbo:
        turbo_bundled = [
            p for p in sorted(BUNDLED_TURBO_SETTINGS_DIR.glob("*.ini")) if not p.name.startswith("_")
        ]
    if turbo_bundled:
        folders: tuple[tuple[str, Path, bool], ...] = (
            ("bundled", BUNDLED_TURBO_SETTINGS_DIR, False),
            ("user", USER_SETTINGS_DIR, True),
        )
    else:
        folders = (
            ("bundled", BUNDLED_SETTINGS_DIR, False),
            ("user", USER_SETTINGS_DIR, False),
        )
    for source, folder, skip_legacy_bundled in folders:
        if not folder.exists():
            continue
        for path in sorted(folder.glob("*.ini")):
            if path.name.startswith("_"):
                continue
            if skip_legacy_bundled and path.name.lower() in BUNDLED_LEGACY_PRESET_FILENAMES:
                continue
            try:
                key = str(path.resolve()).lower()
            except OSError:
                key = str(path).lower()
            if key in seen:
                continue
            seen.add(key)
            yield source, path


def load_settings(engine: str | None = None) -> list[SettingProfile]:
    profiles: list[SettingProfile] = []
    for index, (source, path) in enumerate(_settings_paths(engine=engine), start=1):
        name = re.sub(r"^[a-z0-9]+[.)]\s*", "", path.stem, flags=re.IGNORECASE)
        name = name.replace(" - ", " / ")
        if source == "user":
            name = f"User / {name}"
        profiles.append(
            SettingProfile(
                index=index,
                source=source,
                path=path,
                label=f"{index}. {name}",
                description=setting_description(path),
                values=parse_settings(path),
            )
        )
    return profiles


def write_custom_settings(
    base_setting: SettingProfile, custom_values: dict[str, str]
) -> SettingProfile:
    import threading

    values = merged_settings_values(base_setting, custom_values)
    CUSTOM_SETTINGS_DIR.mkdir(parents=True, exist_ok=True)
    path = CUSTOM_SETTINGS_DIR / f"custom.{os.getpid()}.{threading.get_ident()}.ini"
    tmp_path = path.with_name(f"{path.stem}.tmp.ini")
    lines = ["description = Custom UI settings"]
    for key in SETTING_KEYS:
        if key in values:
            lines.append(f"{key} = {values[key]}")
    try:
        tmp_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
        os.replace(str(tmp_path), str(path))
    except OSError:
        try:
            tmp_path.unlink(missing_ok=True)
        except OSError:
            pass
        raise
    return SettingProfile(
        index=base_setting.index,
        source="custom",
        path=path,
        label="Custom",
        description="Custom UI settings",
        values=values,
    )


def write_user_settings_preset(
    base_setting: SettingProfile,
    custom_values: dict[str, str],
    output_path: str | Path,
    description: str = "User custom settings",
) -> Path:
    values = merged_settings_values(base_setting, custom_values)
    USER_SETTINGS_DIR.mkdir(parents=True, exist_ok=True)
    path = Path(output_path)
    if path.suffix.lower() != ".ini":
        path = path.with_suffix(".ini")
    if not path.is_absolute():
        path = USER_SETTINGS_DIR / path
    lines = [f"description = {description}"]
    for key in SETTING_KEYS:
        if key in values:
            lines.append(f"{key} = {values[key]}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


# ---------------------------------------------------------------------------
# Preprocessing
# ---------------------------------------------------------------------------

def _get_preprocess_mode(values: dict[str, str] | None) -> str | None:
    if not values:
        return None
    mode = str(values.get("preprocessMode", "")).strip().lower()
    if mode == "none" or not mode:
        return None
    return mode


def _preprocessed_image_path(image_path: Path, mode: str) -> Path:
    cache_dir = image_path.parent / ".preprocessed"
    return cache_dir / f"{image_path.stem}.{mode}{image_path.suffix}"


def preprocess_input_image(
    image_path: str | Path, setting: SettingProfile
) -> Path:
    image_path = Path(image_path)
    mode = _get_preprocess_mode(setting.values)
    if mode is None:
        return image_path

    output_path = _preprocessed_image_path(image_path, mode)
    try:
        if (
            output_path.exists()
            and output_path.stat().st_mtime >= image_path.stat().st_mtime
        ):
            return output_path
    except OSError:
        pass

    if mode == "luma_band":
        # Delayed import to avoid circular deps at module load time.
        luma_band = __import__("preprocess.luma", fromlist=["luma_band"]).luma_band
        return luma_band(image_path, output_path=output_path)
    raise PreprocessError(f"unsupported preprocess mode: {mode}")


# ---------------------------------------------------------------------------
# Image naming
# ---------------------------------------------------------------------------

def image_identity(image_path: str | Path) -> tuple[str, str]:
    """Naming identity ``(stem, extension)`` of an image.

    The extension is lower-cased without its dot so ``.PNG`` and ``.png``
    share one backup/output folder. This always uses the actual filename;
    callers that preprocess an image must pass the original path separately
    when choosing its output and preview paths.
    """
    image_path = Path(image_path)
    return image_path.stem, image_path.suffix.lstrip(".").lower()


def generator_output_dir(
    image_path: str | Path, output_dir: str | Path = GENERATED_OUTPUT_DIR
) -> Path:
    """Folder that collects the JSON outputs of one image."""
    stem, ext = image_identity(image_path)
    return Path(output_dir) / stem / ext


def generator_output_base(
    image_path: str | Path, output_dir: str | Path = GENERATED_OUTPUT_DIR
) -> Path:
    """Base path (without extension) the generator writes its JSONs to."""
    stem, _ext = image_identity(image_path)
    return generator_output_dir(image_path, output_dir) / stem


# ---------------------------------------------------------------------------
# Output discovery
# ---------------------------------------------------------------------------

def _json_belongs_to_image(path: Path, stem: str) -> bool:
    """True when *path* is a JSON of the image named *stem*.

    Only the exact final name ``<stem>.json`` and numbered checkpoints
    ``<stem>.<number>.json`` count. Sibling images such as ``logo-2.json``
    and renamed files like ``logo-backup.json`` belong to something else
    and are never picked up.
    """
    name_stem = path.stem
    if name_stem == stem:
        return True
    if name_stem.startswith(f"{stem}."):
        return name_stem[len(stem) + 1:].isdigit()
    return False


def generated_jsons(
    image_path: str | Path, output_dir: str | Path = GENERATED_OUTPUT_DIR
) -> list[Path]:
    """JSONs generated for *image_path*, newest first.

    Current layout: ``<output_dir>/<stem>/<ext>/`` holds exactly this image's
    JSONs. Legacy reads kept for older runs: the shared ``<output_dir>/<stem>/``
    root, the ``<stem>/`` folder beside the image, and JSONs sitting next to
    the image itself. A file counts only when its name is exactly
    ``<stem>.json`` or a numbered checkpoint ``<stem>.<number>.json`` — e.g.
    ``logo-2.json`` never belongs to ``logo`` — and sibling extension folders
    are never scanned. Numbered checkpoints stay in the result for the
    generation-time polling; default selection uses final_output_json().
    """
    image_path = Path(image_path)
    stem, ext = image_identity(image_path)
    output_dir = Path(output_dir)
    candidates: list[Path] = []
    for folder in (output_dir / stem / ext, output_dir / stem):
        if folder.is_dir():
            candidates.extend(
                path for path in folder.glob("*.json") if _json_belongs_to_image(path, stem)
            )
    beside_folder = image_path.parent / stem
    if beside_folder.is_dir():
        candidates.extend(
            path for path in beside_folder.rglob("*.json") if _json_belongs_to_image(path, stem)
        )
    candidates.extend(
        path for path in image_path.parent.glob("*.json") if _json_belongs_to_image(path, stem)
    )
    scored: list[tuple[float, Path]] = []
    for p in set(candidates):
        try:
            scored.append((p.stat().st_mtime, p))
        except OSError:
            continue
    scored.sort(key=lambda item: item[0], reverse=True)
    return [p for _mtime, p in scored]


def final_output_json(
    image_path: str | Path, output_dir: str | Path = GENERATED_OUTPUT_DIR
) -> Path | None:
    """Locate the finished (non-checkpoint) JSON of one image.

    Search order: the current ``<output_dir>/<stem>/<ext>/<stem>.json``, the
    legacy ``<output_dir>/<stem>/<stem>.json`` root, the JSON beside the
    original image, and the legacy ``<stem>/`` folder beside the image. Only
    an existing exact final path is returned — checkpoints such as
    ``<stem>.500.json`` never qualify, and ``None`` means nothing was found.
    The legacy shared ``out/<stem>/`` root cannot tell which extension the
    original image had, so the current extension folder always wins.
    """
    image_path = Path(image_path)
    stem, ext = image_identity(image_path)
    final_name = f"{stem}.json"
    output_dir = Path(output_dir)
    for candidate in (
        output_dir / stem / ext / final_name,
        output_dir / stem / final_name,
        image_path.parent / final_name,
    ):
        if candidate.is_file():
            return candidate
    beside_folder = image_path.parent / stem
    if beside_folder.is_dir():
        matches = sorted(
            path for path in beside_folder.rglob("*.json") if path.name == final_name
        )
        if matches:
            return matches[0]
    return None


def geometry_shape_count(path: str | Path) -> int:
    return drawable_shape_count(path)


def best_geometry_jsons(paths: Iterable[str | Path]) -> list[Path]:
    best_by_stem: dict[str, tuple[tuple[int, float], Path]] = {}
    for path in paths:
        path = Path(path)
        try:
            mtime = path.stat().st_mtime
        except OSError:
            continue
        base_name = re.sub(r"\.\d+$", "", path.stem)
        key = str(path.with_name(base_name).resolve()).lower()
        score = (geometry_shape_count(path), mtime)
        current = best_by_stem.get(key)
        if current is None or score > current[0]:
            best_by_stem[key] = (score, path)
    return [
        item[1]
        for item in sorted(
            best_by_stem.values(), key=lambda item: item[0][1], reverse=True
        )
    ]


# ---------------------------------------------------------------------------
# Preview / output helpers
# ---------------------------------------------------------------------------

def _preview_stem(image_path: str | Path) -> str:
    stem, ext = image_identity(image_path)
    return f"{stem}.{ext}" if ext else stem


def generator_preview_path(image_path: str | Path) -> Path:
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)
    return PREVIEW_DIR / f"{_preview_stem(image_path)}.preview.png"


def generated_preview_files(image_path: str | Path) -> list[Path]:
    if not PREVIEW_DIR.exists():
        return []
    stem = _preview_stem(image_path)
    entries: list[tuple[float, Path]] = []
    for p in PREVIEW_DIR.glob(f"{stem}.preview*.png"):
        if p.name.lower().endswith(".tmp.png"):
            continue
        try:
            mtime = p.stat().st_mtime
        except OSError:
            continue
        entries.append((mtime, p))
    entries.sort(key=lambda item: item[0], reverse=True)
    return [p for _, p in entries]


# ---------------------------------------------------------------------------
# Command builder
# ---------------------------------------------------------------------------

def turbo_generator_available() -> bool:
    """Return True when the bundled native GPU Turbo generator binary is present."""
    return TURBO_GENERATOR_EXE.is_file()


def resolve_generator_exe(engine: str | None = None) -> Path:
    """Resolve the generator executable for *engine*, falling back to legacy."""
    normalized = str(engine or "").strip().lower()
    if normalized == GENERATOR_ENGINE_TURBO and turbo_generator_available():
        return TURBO_GENERATOR_EXE
    return GENERATOR_EXE


def build_generator_command(
    image_path: str | Path,
    setting: SettingProfile,
    *,
    output_image_path: str | Path | None = None,
    engine: str | None = None,
    subject_mask_path: str | Path | None = None,
    subject_detail: float | None = None,
    bg_detail: float | None = None,
) -> list[str]:
    image_path = Path(image_path)
    output_image_path = Path(output_image_path) if output_image_path is not None else image_path
    exe_path = resolve_generator_exe(engine) if engine is not None else GENERATOR_EXE
    cmd = [
        str(exe_path),
        str(image_path),
        "-settings",
        str(setting.path),
        "-output",
        str(generator_output_base(output_image_path)),
        "-preview",
        str(generator_preview_path(output_image_path)),
    ]
    if exe_path == TURBO_GENERATOR_EXE and subject_mask_path is not None:
        cmd.extend(["-subject-mask", str(Path(subject_mask_path))])
        if subject_detail is not None:
            cmd.extend(["-subject-detail", f"{float(subject_detail):.2f}"])
        if bg_detail is not None:
            cmd.extend(["-bg-detail", f"{float(bg_detail):.2f}"])
    return cmd


# ---------------------------------------------------------------------------
# Generate-page output layout
# ---------------------------------------------------------------------------

# Serializes lookup → copy → allocate so parallel generations can never select
# and then overwrite the same archive path (check-then-copy race).
COPY_ALLOCATION_LOCK = threading.Lock()


def prepare_generation_copies(
    source: str | Path, image_dir: Path, output_dir: Path
) -> tuple[Path, Path]:
    """Archive *source* under ``image_dir/<ext>/`` and allocate its output folder.

    The generator reads the archived copy directly, so ``out/<stem>/<ext>/``
    collects all JSON checkpoints of one image while ``out/`` never holds
    image files. The whole allocation runs under :data:`COPY_ALLOCATION_LOCK`.
    An archived file with the same name but different content raises
    :class:`ValueError`; rename one of the images instead of silently forking
    the outputs. Returns ``(backup_path, output_folder)``.
    """
    source = Path(source)
    stem, ext = image_identity(source)
    with COPY_ALLOCATION_LOCK:
        backup_dir = Path(image_dir) / ext
        backup = backup_dir / source.name
        source_resolved = source.resolve()
        if backup.exists() and backup.resolve() != source_resolved:
            try:
                same_content = filecmp.cmp(source, backup, shallow=False)
            except OSError:
                same_content = True
            if not same_content:
                raise ValueError(
                    f"image {source.name} is already archived with different "
                    f"content at {backup}; rename one of the files and retry"
                )
        if backup.resolve() != source_resolved:
            backup_dir.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, backup)
        _remove_matching_legacy_copy(Path(output_dir) / stem / source.name, backup)
        output_folder = Path(output_dir) / stem / ext
        output_folder.mkdir(parents=True, exist_ok=True)
    return backup, output_folder


def _remove_matching_legacy_copy(legacy: Path, backup: Path) -> None:
    """Delete the pre-1.9.6 working copy in out/ when it matches the archive."""
    if legacy == backup or not legacy.exists():
        return
    try:
        if filecmp.cmp(backup, legacy, shallow=False):
            legacy.unlink()
    except OSError:
        pass
