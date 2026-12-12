# Feature Specification: 1-Click GitHub Auto-Update (`007-self-updater`)

**Feature Branch**: `007-self-updater`  
**Status**: In Progress

## Summary

Add an intuitive, prominent **Updates** button and 1-click **Update & Restart** flow inside the Liquid Glass UI that checks GitHub for newer releases, downloads and verifies the update package, swaps/updates the application safely, and automatically restarts into the new version.

## Functional Requirements

1. **On-Demand & Startup Update Check**:
   - Top-bar button shows current update state (`Updates` / `Update vX.Y.Z` with highlighted badge).
   - Clicking the top-bar button opens the Update modal and triggers an immediate GitHub check (`check_updates(force=True)`).
   - Primary check uses GitHub Releases API (`/repos/alekz37/forza-painter-fh6-enhanced/releases/latest`) with automatic fallback to raw `src/version.py` + `CHANGELOG.md`.
2. **1-Click Install & Restart**:
   - Supports three runtime topologies automatically:
     - `frozen_exe`: downloads `.exe` (or `*onefile*.zip`), verifies PE `MZ` header and optional SHA-256 digest, swaps binary via detached PowerShell helper after process exit, strips `_MEIPASS`/`_PYI_*`, and relaunches.
     - `git`: verifies clean working tree, runs `git fetch` + `git pull --ff-only`, and relaunches Python app via detached helper.
     - `portable_zip`: downloads and safely extracts zip (zip-slip guarded), updates application directories while preserving `runtime/`, `image/`, `out/`, `webui-data/`, and user `.ini` presets, and relaunches.
3. **Safety Guards**:
   - Only `https://` URLs on trusted GitHub hosts (`github.com`, `api.github.com`, `raw.githubusercontent.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`, `codeload.github.com`) are accepted (both initial URL and redirect target).
   - Cannot start an update while a generation or Region Paint pass is active.
   - Never leaves partial `.part` files on failed download/checksum mismatch and cleans up stale `runtime/updates/` directories on next startup.
