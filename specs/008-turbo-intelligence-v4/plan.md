# Implementation Plan: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)

**Spec**: `specs/008-turbo-intelligence-v4/spec.md`

## Architecture

1. **Shape Contract (`engine/src/json_io.rs`, `src/geometry_json.py`, `src/fh6_typecode_import.py`, `src/main.py`, `src/app.py`, `src/region_painter/preview_renderer.py`, `src/ui_bridge/controller.py`, `src/webui/js/ingame_preview.js`)**:
   - Add `ShapeType` IDs `64..69` with exact FH6 `type_code`, `shape_word`, and scale divisors (`128.5` for `64, 65, 66, 67, 69`; `128.4` for `68`).
   - Support optional `data[5]` `skew` cleanly across JSON roundtrip, preview renderers, WebUI live vector preview, and FH6 memory import (`0x70`).
2. **OpenCL Kernels (`engine/kernels/`)**:
   - `common.cl`: Expand `GpuShape` to 64 bytes (`skew` + padding), add `shape_bbox_skew_sc` and `shape_mask_fh6` returning continuous `[0, 1]` mask.
   - `rasterize.cl`: Upgrade `compute_target_gradients` to Multi-Scale Di Zenzo Color Structure Tensor (`d_struct_tensor`), store raw `d_saliency` for progressive perceptual weighting, update `rasterize_shapes_region` for `shape_mask_fh6`, upgrade `mark_visible_shapes` to `compute_layer_visibility` (`vis_contrib`, `vis_pixels`), and add `compute_top_owner_map` + `polish_layer_colors_pass`.
   - `eval_candidates.cl`: Cooperative peak-snapping + 8-ray residual/color-coherence proposals, 2-bin × 10-primitive bandit CDF sampling, 13-float masked Oklab algebraic solver, 10-level alpha + 2-step refinement, variance-consistent `S_e0` delta scoring.
   - `hill_climb.cl`: Masked Oklab optimal color solver, multi-alpha `eval_exact_batch` (4 alpha candidates), 4-orientation primitive swaps, skew mutation family, deterministic compass & single-edge fine polish, alpha floor `12`.
3. **Rust Engine (`engine/src/`)**:
   - `ini.rs` / `cli.rs`: Add `enableGradients`, `enableSkew`, `prunePasses`, `postPolish` and new `shapeMode` aliases.
   - `batch_select.rs`: Tighten `rel_delta_threshold` to `0.78` and add `resolve_post_hc_overlaps`.
   - `gpu_engine.rs` / `main.rs`: 2×10 primitive EMA bandit, progressive perceptual weighting, contribution pruning (`50%, 75%, 90%`), post-pass color polish, relaxed `max_drift = 32.0` with post-HC overlap resolution.
4. **Verification & Benchmarks**:
   - `cargo test --manifest-path engine/Cargo.toml`
   - `pytest` (including Gate 1 pixel parity & end-to-end tests for `64..69` + `skew`)
   - BEFORE vs AFTER benchmarks on `bench_logo`, `bench_scene`, `bench_sprite` (`500L` & `1800L`) and real assets `melo 4k.png`, `albero.jpg` (`500L` & `1800L`).
