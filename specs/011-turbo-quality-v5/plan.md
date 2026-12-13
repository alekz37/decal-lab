# Implementation Plan: Turbo Quality v5 (`011-turbo-quality-v5`)

## Architecture & Changes

1. **Phase 1 — `engine/kernels/hill_climb.cl`**:
   - Compute optimal color in Oklab space in Pass 1 (`target_lab`, `canvas_lab`, `l_ref_lab`), with an opaque-solid fast path (`l_alpha == 255 && !is_gradient_shape`) and masked algebraic Oklab solve for semi-transparent / gradient shapes.
   - Keep `target_rgba` kernel argument index 0 intact so host argument indices remain unchanged.
   - Narrow `polish_color` random RGB perturbation to `fam >= 84` and `±4.0f`.

2. **Phase 2 — `engine/kernels/eval_candidates.cl`**:
   - Ramp `l_smart_prop` probability from `0.28f` to `0.44f` with `progress`.
   - Compute `l_ref_err` and `l_err_thresh` on `lid == 0`, and gate the 8-ray probe in `lid < 32` by `qerr >= l_err_thresh` when `progress > 0.20f && l_ref_err > 1.0f`.

3. **Phase 3 — `engine/kernels/rasterize.cl`, `engine/src/gpu_engine.rs`, `engine/src/main.rs`**:
   - Add `compute_top_contributors_map` storing top-4 contributing layers (`int4 top_idx`, `float4 top_weight`) per pixel, strictly guarding `target_alpha < 128`.
   - Update `polish_layer_colors_pass` to evaluate opaque, semi-transparent, and gradient layers with adaptive damping (`1.0` when `mean_w >= 0.70`, else `semi_damp`) and exact per-layer Oklab verification.
   - Add `reduce_total_canvas_error` and execute 2 passes in `GpuSession::post_polish_colors` with global canvas error rollback guards.

4. **Phase 4 — `engine/kernels/rasterize.cl`, `engine/src/gpu_engine.rs`, `engine/src/main.rs`**:
   - Add `compute_layer_removal_deltas` estimating exact leave-one-out Oklab error change for non-fully-opaque weak layers (`w_eff < 0.995`).
   - At 60% and 88% checkpoints, recycle up to `(stop_at / 50).clamp(4, 20)` non-overlapping weak layers with `removal_delta <= 0.0`.
