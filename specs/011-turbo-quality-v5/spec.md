# Feature Specification: Turbo Quality v5 (`011-turbo-quality-v5`)

**Feature Branch**: `main`  
**Status**: Implementing

## Summary

Significantly improve the visual quality (PSNR, Edge PSNR, RMSE, perceptual DeltaE) of generated `.json` layer sequences in `forza-painter-turbo.exe` at equal layer budgets while preserving high throughput (`<= +5%` wall-clock overhead vs v0.4 baseline).

## Functional Requirements

- **FR-1 — Oklab Color Solver in `hill_climb.cl`**: Align the Pass 1 optimal color solver in `hill_climb_step` from sRGB least-squares to exact Oklab linear/masked algebraic solve (matching `eval_candidates.cl`), and tighten final-round RGB jitter (`fam >= 84`, `±4`) so more mutations refine geometry and edges.
- **FR-2 — Residual-Aware Smart Proposals (`eval_candidates.cl`)**: Scale smart proposal probability progressively (`0.28 -> 0.44` over layer progress) and gate the 8-ray coherence march by residual error (`canvas_lab.w / max(0.25, target_lab.w)`) once `progress > 0.20`, so proposed shapes hug remaining unresolved error boundaries.
- **FR-3 — Multi-Layer Post-Pass Color Polish (`rasterize.cl`, `gpu_engine.rs`, `main.rs`)**: Extend post-pass color refinement to all drawable layers (opaque, semi-transparent, and gradients) using a Top-4 per-pixel contributor map (`compute_top_contributors_map`), 2 damped passes (`0.65`, `0.50` for semi-transparent), per-layer Oklab error verification, and global canvas error monotonicity guards (`reduce_total_canvas_error`) with strict `-resume` prefix immutability.
- **FR-4 — Error-Delta Pruning (`rasterize.cl`, `gpu_engine.rs`, `main.rs`)**: Augment lossless visibility pruning at 60% and 88% checkpoints with conservative error-delta pruning (`compute_layer_removal_deltas`) on low-impact non-overlapping weak layers whose removal does not increase Oklab error (`removal_delta <= 0.0`), capped per pass.

## Hard Gates

- `cargo test --manifest-path engine/Cargo.toml` passes with 0 failures.
- `cargo build --release --manifest-path engine/Cargo.toml` compiles with 0 warnings.
- `.venv/Scripts/python.exe -m pytest -q` passes all existing contract and integration tests untouched.
- OpenCL dispatches stay bounded (`< 50 ms` per enqueue) for Windows TDR safety.
- A/B benchmark (`tests/benchmarks/bench_generators.py` + real HD/4K assets) confirms higher mean PSNR / lower DeltaE with `<= +5%` runtime overhead vs v0.4 baseline.
