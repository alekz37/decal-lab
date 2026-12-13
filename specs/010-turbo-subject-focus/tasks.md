# Tasks: `010-turbo-subject-focus`

- [x] Phase 0: Create GitHub Spec Kit artifacts (`spec.md`, `plan.md`, `tasks.md`) under `specs/010-turbo-subject-focus/`.
- [x] Phase 1: Implement Turbo engine support (`cli.rs`, `ini.rs`, `image_io.rs`, `rasterize.cl`, `hill_climb.cl`, `gpu_engine.rs`, `main.rs`), add Rust unit tests, run `cargo test`, and build `bin/forza-painter-turbo.exe`.
- [x] Phase 2: Implement Python subject detection & auto-detail resolver (`src/preprocess/subject_mask.py`, `src/preprocess/subject_auto.py`), integrate `src/generator_backend.py` and `src/ui_bridge/controller.py`, and verify with unit/contract tests.
- [x] Phase 3: Implement Generate tab Subject Focus UI (`src/webui/index.html`, `src/webui/js/tabs/generate.js`), interactive Subject Mask Editor modal (`src/webui/js/subject_modal.js`), i18n keys (`src/i18n.py`), and preferences (`src/ui_preferences.py`).
- [x] Phase 4: Update PyInstaller packaging (`scripts/make_exe_release.ps1`), complete `tests/test_subject_mask.py`, `tests/test_subject_auto.py`, `tests/test_generator_backend.py`, run `cargo test` + `pytest` + `tests/benchmarks/bench_generators.py`, and run `graphify update .`.
