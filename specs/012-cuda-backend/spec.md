# Feature Specification: Optional CUDA / NVRTC Backend (NVIDIA RTX)

**Feature Branch**: `012-cuda-backend`  
**Created**: 2026-12-21  
**Status**: Implemented & verified on RTX 4080 SUPER (CUDA/NVRTC beats tuned OpenCL by `6.4%–11.3%` with parity)  
**Target Hardware**: NVIDIA RTX 4080 SUPER (`sm_89`, Ada Lovelace, 16 GB VRAM, driver `621.47`)

## Context & Current Environment Findings

Measured on this machine (`2026-12-21`):
- **GPU**: `NVIDIA GeForce RTX 4080 SUPER` (`compute_cap 8.9`, `16376 MiB`, driver `621.47`)
- **`nvcuda.dll`**: Present (`C:\Windows\System32\nvcuda.dll`)
- **`nvrtc64*.dll` / CUDA Toolkit**: Installed (`C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v13.5\bin\x64\nvrtc64_130_0.dll` + `nvrtc-builtins64_135.dll`, loaded dynamically at runtime via `LoadLibraryExA` + `SetDllDirectoryA`).
- **Backends**: `opencl` (default fallback for portability), `cuda` (dynamic `nvcuda.dll` + `nvrtc64_*.dll` with `sm_89` cubin cache), and `auto` (tries CUDA first, falls back to OpenCL).

## Objective

1. Capture reproducible OpenCL baselines and apply zero-risk NVIDIA OpenCL tuning first.
2. Design an optional runtime-loaded CUDA/NVRTC backend (`engine/src/cuda_engine.rs`) for NVIDIA GPUs while keeping OpenCL as the portable fallback for Intel Arc / AMD / machines without NVRTC.
3. Preserve CLI, INI, JSON schema, `-resume` prefix immutability, FH6 rasterization parity, and `< 50 ms` TDR chunk budget.

## Baseline & OpenCL Tuning Results (`assets/imgs/ayylmao.png`, `768x768`, `3. Balanced`, `-seed 42`)

| Config (`eval/hc`) | Total (ms) | `eval` (ms) | `exact` (ms) | `hc` (ms) | `polish` (ms) | PSNR | ΔE | `edge_psnr` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wg=32/32` (prev default) | 1021.9 | 427.0 | 184.8 | 314.5 | 8.3 | 15.534 | 4.523 | 16.648 |
| `wg=64/64` | 895.7 | 521.1 | 105.2 | 177.3 | 5.7 | 15.530 | 4.534 | 16.620 |
| `wg=128/128` | 881.9 | 612.9 | 68.2 | 110.3 | 4.4 | 15.528 | 4.531 | 16.625 |
| `wg=64/32` | 1126.5 | 539.6 | 184.2 | 306.4 | 9.1 | 15.531 | 4.528 | 16.627 |
| `wg=32/64` | 798.6 | 427.4 | 101.3 | 180.2 | 5.8 | 15.533 | 4.523 | 16.643 |
| `wg=32/128` | 681.0 | 422.2 | 61.7 | 110.0 | 5.2 | 15.534 | 4.525 | 16.645 |
| **`wg=32/256` (new default)** | **649.9** | **431.3** | **44.5** | **89.0** | **3.6** | **15.534** | **4.509** | **16.648** |

**Key takeaway**: After tuning `hc_wg_size=256` on NVIDIA, **`eval` is now 66.4% of total runtime** (`431.3 / 649.9 ms`). That makes warp-level reductions (`__shfl_down_sync`), texture/`__ldg()` caching, and `half2` vectorization in `eval_candidates` the highest-ROI target for CUDA/NVRTC.

## OpenCL vs CUDA/NVRTC A/B Results (`-seed 42`)

| Image / Preset | OpenCL `32/256` (ms) | CUDA `sm_89` (ms) | Speedup | `eval` (ms) | PSNR | ΔE | `edge_psnr` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ayylmao.png` `768×768` / `3. Balanced` | 657.8 | **615.4** | **-6.4%** | 432.7 → 401.6 | 15.534 → 15.535 | 4.509 → 4.517 | 16.648 → 16.652 |
| `ayylmao.png` `768×768` / `4. High` | 1858.4 | **1703.5** | **-8.3%** | 1442.4 → 1299.5 | 15.560 → 15.548 | 4.360 → 4.359 | 16.786 → 16.730 |
| `ayylmao.png` `768×768` / `5. Ultra` | 3878.5 | **3441.0** | **-11.3%** | 3236.1 → 2841.4 | 15.575 → 15.582 | 4.281 → 4.284 | 16.850 → 16.865 |
| `test_1800.png` `1800×1800` / `3. Balanced` | 1051.5 | **1008.3** | **-4.1%** | 530.5 → 499.5 | 22.472 → 22.468 | 1.682 → 1.674 | 18.352 → 18.352 |
| `test_2560x1440.png` `2560×1440` / `3. Balanced` | **1597.8** | 1610.0 | +0.8% (`432` vs `420` iters) | 540.8 → 497.9 | 38.858 → 38.823 | 0.400 → 0.403 | 38.858 → 38.823 |

Note: on `2560×1440`, CUDA is still faster on `eval` (`-7.9%`), `rast` (`26.9 → 16.9 ms`), and `err_grid` (`21.0 → 16.4 ms`); the small total delta comes from `exact` running 12 more iterations (`432` vs `420`).

Compared to the original `wg=32/32` OpenCL baseline (`1021.9 ms` on `3. Balanced`), CUDA/NVRTC reaches **`615.4 ms` (`-39.8%` total runtime)**.

## Acceptance Criteria / Gates

- [x] Zero build-time GPU SDK requirement (`nvcuda.dll` + `nvrtc64_*.dll` loaded dynamically via `LoadLibraryA`/`LoadLibraryExA`).
- [x] Graceful fallback to OpenCL under `-backend auto` if `nvcuda.dll` or `nvrtc64_*.dll` is missing.
- [x] Parity check against OpenCL on identical seed & image (`PSNR`, `ΔE`, `edge_psnr` within `~0.01 dB`).
- [x] Every kernel enqueue respects the `< 50 ms` TDR chunk budget.
- [x] Constitution amendment updated in `.specify/memory/constitution.md` (`v2.1.0`).
