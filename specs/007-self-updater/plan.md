# Implementation Plan: 1-Click GitHub Auto-Update (`007-self-updater`)

**Spec**: `specs/007-self-updater/spec.md`

## Architecture Overview

1. **`src/app_config.py`**:
   - Add `UPDATE_GITHUB_REPO`, `UPDATE_LATEST_RELEASE_API_URL`, and `UPDATE_DOWNLOAD_TIMEOUT_SECONDS`.
2. **`src/self_updater.py`**:
   - URL trust validation (`is_trusted_github_url`), install-mode detection (`detect_install_mode`), GitHub release asset selector (`select_release_asset`), and update checker (`check_github_update`).
   - Streaming downloader (`download_update_asset`) with SHA-256 verification and progress callbacks, PE validation (`verify_pe_executable`), PyInstaller env sanitizer (`sanitized_relaunch_env`), zip-slip-safe extractor (`safe_extract_zip`), and PowerShell 5.1 detached updater/relaunch script builders (`build_frozen_updater_ps1`, `build_source_relaunch_ps1`, `install_and_restart`).
3. **`src/ui_bridge/controller.py`**:
   - `check_updates(force=False)` with live `"checking"` status emission.
   - `install_update()` background worker with generation/region-paint guards, live `"downloading"`/`"installing"`/`"restarting"` push events, graceful `shutdown()`, and exit so the detached script completes replacement and relaunch.
4. **UI (`src/webui/index.html`, `src/webui/styles/layout.css`, `src/webui/js/app.js`, `src/i18n.py`)**:
   - Top-bar pill button with status text & badge + modal progress bar + `Update & Restart` button + 6-language i18n keys.
5. **Packaging & Tests (`scripts/make_exe_release.ps1`, `tests/test_self_updater.py`)**:
   - Include `self_updater` hidden import in PyInstaller build and verify all updater behaviors with unit tests.
