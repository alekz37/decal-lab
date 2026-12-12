# Tasks: `008-turbo-intelligence-v4`

- [x] Step 0: Create Spec Kit artifacts (`spec.md`, `plan.md`, `tasks.md`), update `tests/benchmarks/bench_generators.py` renderer + edge metrics, and capture BEFORE baseline metrics.
- [x] Step 1: Extend shape contract (`64..69` + optional `skew`) across `json_io.rs`, `geometry_json.py`, `internal_classes.py`, `game_profiles.py`, `main.py`, `fh6_typecode_import.py`, `preview_renderer.py`, `app.py`, `controller.py`, `ingame_preview.js`, `generator_backend.py`, `index.html`, `generate.js`.
- [x] Step 2: Implement OpenCL Turbo Intelligence v4 kernels (`common.cl`, `rasterize.cl`, `eval_candidates.cl`, `hill_climb.cl`).
- [x] Step 3: Implement Rust orchestration (`ini.rs`, `cli.rs`, `batch_select.rs`, `gpu_engine.rs`, `main.rs`) and build `bin/forza-painter-turbo.exe`.
- [x] Step 4: Add Gate 1 parity + end-to-end tests in `tests/test_new_primitives.py` & `tests/test_turbo_engine_contract.py`, run `cargo test` + `pytest`, run AFTER benchmarks, write `benchmark-v0.4.md`, and run `graphify update .`.
