# Feature Specification: Turbo Subject Focus (`010-turbo-subject-focus`)

**Feature Branch**: `main`  
**Status**: Implemented

## Summary

Add automatic main-subject recognition and soft per-pixel detail allocation to `forza-painter-turbo.exe`, controlled by a Turbo-only UI switch, interactive subject-mask editing when enabled, independent Subject and Background detail levels, and a reactive Auto mode that adapts to the active preset/custom settings before generation (while Manual mode remains locked).

## Functional Requirements

- **FR-1 — Main-Subject Detection**: Automatically detect the main subject using `u2netp.onnx` via `cv2.dnn`, downloaded on-demand to `DATA_ROOT/runtime/models/u2netp.onnx`, with seamless offline fallback to classical OpenCV border-prior Lab saliency (plus optional face detection boost).
- **FR-2 — Turbo-Only Subject Focus Switch**: Expose a Turbo-only Subject Focus switch in the Generate tab. When OFF, `forza-painter-turbo.exe` runs bit-identically with zero extra CLI flags or overhead.
- **FR-3 — Interactive Subject Selection Editing**: When the switch is ON, allow the user to preview and interactively edit the subject mask via a dedicated Subject Mask Editor modal (brush `+`, eraser `-`, rectangle/ellipse add/subtract, brush size, edge feathering, undo/redo, invert, auto re-detect, reset). Masks are persisted per image under `DATA_ROOT/runtime/subject-masks/` as `<sha256_prefix>.auto.png` and `<sha256_prefix>.edited.png`.
- **FR-4 — Independent Subject & Background Detail + Auto/Manual Mode**: Provide independent Subject Detail (`1.00..=3.50` in UI; engine accepts `0.5..=4.0`) and Background Detail (`0.20..=1.00` in UI; engine accepts `0.20..=1.50`) controls, plus a mode selector (`Auto (from preset)` vs `Manual`).
- **FR-5 — Reactive Auto Adaptation vs Locked Manual Mode**:
  - In `Auto` mode, whenever the preset or custom settings (`stopAt`, `maxResolution`, `randomSamples`, `perceptualWeight`, `batchK`, `shapeMode`) change before generation, the UI immediately recalculates Subject and Background detail values, AND Python recomputes them on the final resolved settings at launch time.
  - In `Manual` mode, changing presets or custom settings MUST NOT alter user-chosen Subject/Background detail values.
  - Dragging either detail slider while in `Auto` mode automatically switches the mode to `Manual` so user edits are preserved.

## Edge Cases & Compatibility

- **Transparent RGBA Images**: Pixels with `target_alpha < 128` strictly preserve negative spill-penalty weights untouched.
- **Multi-Image Queue**: Each queued image resolves its own `.edited.png` (if present) or `.auto.png` mask and corresponding `coverage` ratio.
- **Offline / Missing ONNX Model**: Missing network or model file triggers silent fallback to OpenCV classical saliency without interrupting workflow.
- **Background Stability Floor**: Enforce background weight floor `>= 0.20` and an unweighted pixel count guard in `hill_climb.cl` so valid background shapes are never discarded at `stride > 1`.
- **Drop-In Compatibility & Legacy Fallback**: `forza-painter-geometrize-go.exe` remains completely untouched; `-resume` workflows and stdout ETA logs remain compatible; all OpenCL dispatches stay under `< 50 ms` for Windows TDR safety.

## Hard Gates

- **Rust Unit Tests**: `cargo test --manifest-path engine/Cargo.toml` passes (CLI/INI parsing, clamping, `load_subject_mask`, parity when disabled).
- **Python Contract & Unit Tests**: `pytest` passes (`tests/test_subject_mask.py`, `tests/test_subject_auto.py`, `tests/test_generator_backend.py`, plus full existing suite).
- **Objective Benchmark**: `tests/benchmarks/bench_generators.py` confirms improved Subject PSNR / DeltaE at equal layer count with `< 1%` GPU wall-clock overhead.
