from __future__ import annotations

import os
from pathlib import Path
import sys
from typing import Mapping


SOURCE_DIR = Path(__file__).resolve().parent
APP_DATA_DIR_NAME = "ForzaPainterFH6"
PORTABLE_FLAG_NAME = "portable.flag"


def resolve_app_paths(
    *,
    frozen: bool | None = None,
    executable: str | Path | None = None,
    meipass: str | Path | None = None,
    source_dir: Path | None = None,
    env: Mapping[str, str] | None = None,
) -> tuple[Path, Path, Path, Path]:
    """Resolve (ROOT, RESOURCE_ROOT, DATA_ROOT, USER_OUTPUT_ROOT).

    When running from source (not frozen), all four resolve to the repository
    root so local development and tests behave unchanged.
    When running as a frozen executable, internal writable data lives under
    %LOCALAPPDATA%\\ForzaPainterFH6 and user-facing outputs under
    ~/Documents/ForzaPainterFH6 unless portable mode (portable.flag beside
    the executable) or FORZA_PAINTER_DATA_DIR is set.
    """
    src_dir = (source_dir or SOURCE_DIR).resolve()
    is_frozen = bool(getattr(sys, "frozen", False)) if frozen is None else bool(frozen)
    if not is_frozen:
        root = src_dir.parent
        return (root, root, root, root)

    exe_path = Path(executable if executable is not None else sys.executable).resolve()
    root = exe_path.parent
    raw_meipass = meipass if meipass is not None else getattr(sys, "_MEIPASS", root)
    resource_root = Path(raw_meipass).resolve()

    env_map = os.environ if env is None else env
    override_dir = str(env_map.get("FORZA_PAINTER_DATA_DIR") or "").strip()
    if override_dir:
        data_root = Path(override_dir).expanduser().resolve()
        return (root, resource_root, data_root, data_root)

    if (root / PORTABLE_FLAG_NAME).exists():
        return (root, resource_root, root, root)

    local_app_data = str(env_map.get("LOCALAPPDATA") or "").strip()
    if local_app_data:
        data_root = (Path(local_app_data).expanduser() / APP_DATA_DIR_NAME).resolve()
    else:
        data_root = (Path.home() / "AppData" / "Local" / APP_DATA_DIR_NAME).resolve()

    documents = Path.home() / "Documents"
    user_output_root = (documents / APP_DATA_DIR_NAME).resolve() if documents.is_dir() else data_root
    return (root, resource_root, data_root, user_output_root)


ROOT, RESOURCE_ROOT, DATA_ROOT, USER_OUTPUT_ROOT = resolve_app_paths()
