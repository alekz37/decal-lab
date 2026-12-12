# Implementation Plan: Turbo Extreme Speed (`006-turbo-extreme-speed`)

**Spec**: `specs/006-turbo-extreme-speed/spec.md`

## Architecture Overview

1. **OpenCL Fast Math (`engine/kernels/common.cl`)**:
   - 257-entry `__constant float SRGB_TO_LIN_LUT[257]` with `fma` interpolation.
   - `fast_cbrt` using IEEE-754 bit-hack + Halley + Newton iterations.
   - `linear_to_srgb_c` + `oklab_to_rgb255` inverse transform for `lid == 0` color solve.
2. **`float4` Memory Layout & GPU Preview (`engine/kernels/rasterize.cl`, `error_grid.cl`)**:
   - `target_lab`: `float4(L, A, B, +weight | -trans_penalty)` (removes `d_pixel_weight` and runtime `d_trans_dist`).
   - `canvas_lab`: `float4(L, A, B, weighted_e0)` (updated once in `rasterize_shapes_region` and `refresh_canvas_errors`).
   - `canvas_rgb`: `float4(R, G, B, 0)` for coalesced 128-bit memory transactions.
   - `downsample_canvas_preview` kernel produces `uchar4` preview directly at `max_preview_size`.
3. **Single-Pass Algebraic Screening & Hill-Climb (`engine/kernels/eval_candidates.cl`, `hill_climb.cl`)**:
   - `generate_and_eval_candidates` computes 11 weighted sums in 1 pass over `target_lab` and `canvas_lab` and evaluates candidate alphas algebraically in `lid == 0`.
   - `reduce_best_per_chunk` accepts dynamic `chunk_size` to cap readbacks at `<= 512` shapes.
   - `hill_climb_step` reads precomputed `canvas_lab.w` and uses progressive `max_px` (`4096 -> 8192 -> 16384`).
4. **Rust Engine (`engine/src/`)**:
   - `opencl_ffi.rs`: optional `clGetProgramInfo` / `clCreateProgramWithBinary` disk cache keyed by FNV-1a hash of source + build options + device identity.
   - `gpu_engine.rs`: dynamic `eval_wg_size` (`32` NVIDIA / `64` default), invariant arg pre-binding, tapered hill-climb rounds, GPU preview readback.
   - `batch_select.rs`: adaptive `hill_climb_pad` and dynamic `batchK` up to `12`.
   - `json_io.rs`: zero-copy `BufWriter` JSON writer.
   - `image_io.rs` & `main.rs`: direct `uchar4` PNG preview saving.
5. **Python UI Bridge (`src/generator_backend.py`, `src/ui_bridge/controller.py`)**:
   - `0.05s` poll interval and `0.10s` UI progress/log throttling with full primitive line matching.
