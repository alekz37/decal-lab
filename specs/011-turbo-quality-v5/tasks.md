# Tasks: Turbo Quality v5 (`011-turbo-quality-v5`)

- [x] **Step 0**: Create Spec Kit docs (`spec.md`, `plan.md`, `tasks.md`) and capture v0.4 baseline binary & metrics.
- [x] **Step 1**: Implement Phase 1 (Oklab Color Solver for opaque solids in `engine/kernels/hill_climb.cl`) + `cargo test` & release build.
- [~] **Step 2**: Tested residual-aware smart proposals in `engine/kernels/eval_candidates.cl` — **reverted** after A/B gate showed `-0.88 dB` regression on `scene` and `-0.07 dB` on `melo_4k`.
- [x] **Step 3**: Implement Phase 3 (Multi-Layer Post-Pass Color Polish in `rasterize.cl`, `gpu_engine.rs`, `main.rs`) + `cargo test` & release build.
- [x] **Step 4**: Implement Phase 4 (Error-Delta Pruning in `rasterize.cl`, `gpu_engine.rs`, `main.rs`) + `cargo test` & `pytest`.
- [x] **Step 5**: Run full A/B benchmark vs v0.4 baseline, write `benchmark-v0.5.md`, sync `graphify-out/`.
- [x] **Step 6**: Adversarial bug hunt across all modified code, resolve BUG-1 through BUG-6, re-verify tests & benchmarks, and sync `graphify-out/`.
