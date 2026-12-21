# Implementation Plan: Optional CUDA / NVRTC Backend

## Phase 1 — OpenCL NVIDIA Quick Wins (Done / Immediate)
- [x] Run `DECAL_LAB_PROFILE=1` baseline on RTX 4080 SUPER.
- [x] Sweep `eval_wg_size` / `hc_wg_size` (`32`, `64`, `128`, `256`).
- [x] Update `is_nvidia` default in `engine/src/gpu_engine.rs` to `eval_wg_size=32`, `hc_wg_size=256.min(max_wg)` (`-36.4%` runtime).
- [ ] Optional follow-up: evaluate `__read_only image2d_t` sampler for `target_lab` / `mip1` / `mip2` in OpenCL.

## Phase 2 — Prerequisite: NVRTC Runtime Availability
- `nvcuda.dll` is already installed with the NVIDIA driver.
- `nvrtc64_*.dll` is **not** installed on this PC yet; install CUDA Toolkit (or bundle redistributable `nvrtc64_*.dll` + `nvrtc-builtins64_*.dll`) before compiling/testing Phase 3 on-device.

## Phase 3 — Dynamic CUDA / NVRTC Backend (`engine/src/cuda_ffi.rs` & `engine/src/cuda_engine.rs`)
- Mirror `engine/src/opencl_ffi.rs` pattern: dynamic `LoadLibraryA` / `GetProcAddress`, zero build-time link deps.
- JIT compile embedded `.cu` kernels with `-arch=sm_89` (or detected compute capability) and `--use_fast_math`, with disk PTX/cubin cache keyed by source hash + arch + flags.
- Optimize `eval_candidates` (now 66% of runtime after Phase 1):
  - `__shfl_down_sync(0xffffffff, ...)` warp reductions (replaces disabled `cl_khr_subgroups` path on NVIDIA OpenCL).
  - `__ldg()` for read-only `target_lab` / `mip1` / `mip2` reads.
  - `half2` / `__half22float2` vectorized loads for `mip1` / `mip2`.
- Use CUDA Streams for `eval` → `exact` → `hc` → `rasterize` → `err_grid` to cut launch latency, plus pinned host memory for async `preview` / `checkpoint` transfers.
- Expose behind `-backend auto|opencl|cuda` (default `opencl` until benchmark gate passes).

## Phase 4 — Quality & Performance Gate
- Compare OpenCL vs CUDA on identical seed/images (`1800×1800` and `2560×1440`) with `DECAL_LAB_PROFILE=1` and `-metrics`.
- Verify `cargo test --workspace` and existing Python contract tests (`pytest`).
- Amend `.specify/memory/constitution.md` Principles I & V once CUDA is verified.
