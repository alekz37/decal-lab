from __future__ import annotations

from app_paths import DATA_ROOT, SOURCE_DIR, USER_OUTPUT_ROOT


# ---------------------------------------------------------------------------
# Paths
# ---------------------------------------------------------------------------
APP_DIR = SOURCE_DIR
PROBE_DIR = DATA_ROOT / "webui-data" / "probes"
SESSION_PATH = PROBE_DIR / "current-fh6-session.json"
FULL_SHAPE_ROOT = DATA_ROOT / "runtime" / "full-shape-io"
# Generate-page outputs: image/<ext>/ archives every source image that was
# sent to the generator; out/<image stem>/<ext>/ collects the JSON files of
# one image and never holds images.
GENERATED_IMAGE_DIR = USER_OUTPUT_ROOT / "image"
GENERATED_OUTPUT_DIR = USER_OUTPUT_ROOT / "out"


# ---------------------------------------------------------------------------
# Limits & thresholds
# ---------------------------------------------------------------------------
MEMORY_SNAPSHOT_LIMIT_MB = 2048
PREVIEW_MAX = 520
DETAILED_LOG_OUTPUT_LIMIT = 50000
DETAILED_LOG_MEMORY_LIMIT = 120000
FH6_AUTO_LOCATE_MAX_SECONDS = 300
FH6_AUTO_LOCATE_TIMEOUT_SECONDS = 360
UPDATE_CHECK_TIMEOUT_SECONDS = 8
UPDATE_DOWNLOAD_TIMEOUT_SECONDS = 30


# ---------------------------------------------------------------------------
# Update URLs
# ---------------------------------------------------------------------------
UPDATE_GITHUB_REPO = "alekz37/forza-painter-fh6-enhanced"
UPDATE_LATEST_RELEASE_API_URL = (
    f"https://api.github.com/repos/{UPDATE_GITHUB_REPO}/releases/latest"
)
UPDATE_VERSION_URL = (
    f"https://raw.githubusercontent.com/{UPDATE_GITHUB_REPO}/main/src/version.py"
)
UPDATE_CHANGELOG_URL = (
    f"https://raw.githubusercontent.com/{UPDATE_GITHUB_REPO}/main/CHANGELOG.md"
)
UPDATE_RELEASE_URL = f"https://github.com/{UPDATE_GITHUB_REPO}/releases/latest"
MARKET_URL = "https://painter6.com"


# ---------------------------------------------------------------------------
# Theme colours (dark)
# ---------------------------------------------------------------------------
class Theme:
    BG = "#0d1117"
    PANEL = "#151b23"
    PANEL_ALT = "#1c2430"
    INPUT = "#0b1017"
    TEXT = "#e6edf3"
    MUTED = "#9aa7b4"
    ACCENT = "#58a6ff"
    ACCENT_DARK = "#1f6feb"
    WARN = "#f2cc60"
    BORDER = "#303d4f"
    BUTTON = "#263241"
    BUTTON_ACTIVE = "#334456"
