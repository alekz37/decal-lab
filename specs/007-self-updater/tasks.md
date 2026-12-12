# Tasks: `007-self-updater`

- [x] Create Spec Kit artifacts (`spec.md`, `plan.md`, `tasks.md`).
- [x] Add GitHub Releases API constants in `src/app_config.py`.
- [x] Implement `src/self_updater.py` (check, download, verify, stage, detached relaunch).
- [x] Integrate `check_updates(force=...)` and `install_update()` in `src/ui_bridge/controller.py`.
- [x] Upgrade UI button, modal progress, JS events, and 6-language i18n strings.
- [x] Update `scripts/make_exe_release.ps1` hidden imports.
- [x] Add comprehensive unit tests in `tests/test_self_updater.py`, run `pytest`, and sync `graphify update .`.
