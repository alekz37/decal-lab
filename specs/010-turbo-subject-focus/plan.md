# Implementation Plan: Turbo Subject Focus (`010-turbo-subject-focus`)

**Spec**: `specs/010-turbo-subject-focus/spec.md`

## Architecture & Contracts

1. **Phase 1 — Rust/OpenCL Engine (`engine/src/cli.rs`, `engine/src/ini.rs`, `engine/src/image_io.rs`, `engine/kernels/rasterize.cl`, `engine/kernels/hill_climb.cl`, `engine/src/gpu_engine.rs`, `engine/src/main.rs`)**:
   - **CLI Flags (`cli.rs`)**: `-subject-mask <path>`, `-subject-detail <float>` (`0.5..=4.0`, default `1.0`), `-bg-detail <float>` (`0.20..=1.50`, default `1.0`).
   - **INI Keys (`ini.rs`)**: `subjectFocusEnabled` (`bool`), `subjectDetailMode` (`auto` | `manual`), `subjectDetail` (`f32`), `bgDetail` (`f32`).
   - **Mask Loading (`image_io.rs`)**: `load_subject_mask(path, width, height) -> Result<Vec<f32>, String>` converting luma8 resized via `FilterType::Triangle` into `[0.0, 1.0]`.
   - **Kernel Weight Modulation (`rasterize.cl`, `gpu_engine.rs`, `main.rs`)**:
     - Upload `d_subject_mask` (`float` per pixel; uniform `1.0` when disabled) to `GpuSession`.
     - Progressive 3-stage ramp (`stage_alpha`: `0.30 -> 0.70 -> 1.00` at `0% / 18% / 40%` of `stop_at`), active whenever `subject_mask` is enabled or `perceptual_weight > 0.0`.
     - For opaque pixels (`target_alpha[idx] >= 128`):
       - `fg_eff = 1.0 + stage_alpha * (fg_weight - 1.0)`
       - `bg_eff = 1.0 + stage_alpha * (bg_weight - 1.0)`
       - `w_subj = mix(bg_eff, fg_eff, M)`
       - `edge_scale = mix(min(1.0, bg_eff), 1.0, M)`
       - `target_lab[idx].w = w_subj * (1.0 + 2.5 * stage_pw * S * edge_scale)`
     - Preserve negative spill weights on `target_alpha[idx] < 128`; run `normalize_pixel_weights()` after each stage update.
   - **Hill-Climb Stability (`hill_climb.cl`)**: Guard `stride > 1` low-sample rejection using unweighted pixel count (`px_cnt < 4`) alongside `cnt < 1e-3` so low-weight background shapes remain evaluable.

2. **Phase 2 — Python Detection, Auto-Resolver & Controller (`src/preprocess/subject_mask.py`, `src/preprocess/subject_auto.py`, `src/generator_backend.py`, `src/ui_bridge/controller.py`)**:
   - **Subject Detection (`src/preprocess/subject_mask.py`)**: Two-tier pipeline (`u2netp.onnx` via `cv2.dnn` with on-demand download to `DATA_ROOT/runtime/models/u2netp.onnx`, automatic fallback to OpenCV Lab border-prior saliency + optional face boost), soft Gaussian feathering, per-image `.auto.png` / `.edited.png` cache under `DATA_ROOT/runtime/subject-masks/`, coverage & base64 preview output.
   - **Auto Detail Resolver (`src/preprocess/subject_auto.py`)**: Pure deterministic `compute_auto_subject_detail(settings, mask_coverage=None)` adapting `subjectDetail` and `bgDetail` to `stopAt`, `perceptualWeight`, `maxResolution`, `randomSamples`, `batchK`, and `mask_coverage`:
     - Draft (`800L`, `pw=0.00`): `1.90` / `0.45`
     - Compact (`1200L`, `pw=0.40`): `2.10` / `0.45`
     - Balanced (`1800L`, `pw=0.45`): `2.00` / `0.55`
     - High (`2400L`, `pw=0.55`): `1.85` / `0.65`
     - Ultra (`2800L`, `pw=0.65`): `1.75` / `0.72`
     - Master (`2950L`, `pw=0.75`): `1.65` / `0.78`
   - **Backend & API (`generator_backend.py`, `controller.py`)**: Extend `build_generator_command(...)` with optional Turbo-only subject flags; expose `detect_subject_mask`, `save_subject_mask_edits`, `reset_subject_mask`, `compute_auto_subject_detail_api`; integrate `payload["subject_focus"]` in `start_generate`.

3. **Phase 3 — WebUI & Subject Mask Editor (`src/webui/index.html`, `src/webui/js/tabs/generate.js`, `src/webui/js/subject_modal.js`, `src/i18n.py`, `src/ui_preferences.py`)**:
   - Add Turbo-only Subject Focus card (`data-turbo-only="true"`) with master switch, mask status/coverage badge, "Edit subject selection" & "Re-detect" buttons, preview overlay toggle, `Auto (from preset)` / `Manual` segmented mode toggle, and Subject/Background detail sliders.
   - Bind reactive JS auto-sync listeners to preset/custom setting changes when in `Auto` mode; switch to `Manual` on manual slider drag; keep `Manual` values locked across preset/custom edits.
   - Build `SubjectModal` (`src/webui/js/subject_modal.js`) with brush `+`, eraser `-`, rectangle/ellipse add/subtract, brush size, feathering, undo/redo, invert, auto re-detect, reset, and save.

4. **Phase 4 — Packaging, Tests & Benchmarks (`scripts/make_exe_release.ps1`, `tests/test_subject_mask.py`, `tests/test_subject_auto.py`, `tests/test_generator_backend.py`, `tests/benchmarks/bench_generators.py`)**:
   - Update PyInstaller hidden imports for `preprocess.subject_mask` and `preprocess.subject_auto`.
   - Add Rust and Python unit/contract tests, run `cargo test` and `pytest`, execute Subject vs Background benchmarks, and run `graphify update .`.
