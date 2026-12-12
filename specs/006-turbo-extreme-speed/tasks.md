# Tasks: `006-turbo-extreme-speed`

- [x] **Step 0**: Capture before-baseline benchmarks (`bench_generators.py` 500L/1800L + `melo 4k.png` Balanced/Ultra).
- [x] **Step 1**: Create Spec Kit documentation (`spec.md`, `plan.md`, `tasks.md`).
- [x] **Step 2**: Implement `SRGB_TO_LIN_LUT`, `fast_cbrt`, and `oklab_to_rgb255` in `engine/kernels/common.cl`.
- [x] **Step 3**: Implement `float4` VRAM packing, `refresh_canvas_errors`, `downsample_canvas_preview`, and simplified `error_grid.cl`.
- [x] **Step 4**: Implement single-pass algebraic screening and dynamic `reduce_best_per_chunk` in `engine/kernels/eval_candidates.cl`.
- [x] **Step 5**: Optimize `engine/kernels/hill_climb.cl` (`float4`, precomputed `e0`, progressive `max_px`, adaptive `orig_boxes`).
- [x] **Step 6**: Update `opencl_ffi.rs` (binary cache), `gpu_engine.rs`, `batch_select.rs`, `image_io.rs`, `json_io.rs`, and `main.rs`.
- [x] **Step 7**: Throttle WebView2 IPC updates in `src/generator_backend.py` and `src/ui_bridge/controller.py`.
- [x] **Step 8**: Run `cargo test`, build release `.exe`, run `pytest`, capture after-benchmarks (`benchmark-v0.3.md`), and run `graphify update .`.
