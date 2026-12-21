# Feature Specification: Optional CUDA / NVRTC Backend (NVIDIA RTX)

**Feature Branch**: `012-cuda-backend`  
**Created**: 2026-12-21  
**Status**: Planned (OpenCL NVIDIA tuning complete; CUDA prototype pending NVRTC availability)  
**Target Hardware**: NVIDIA RTX 4080 SUPER (`sm_89`, Ada Lovelace, 16 GB VRAM, driver `621.47`)

## Context & Current Environment Findings

Measured on this machine (`2026-12-21`):
- **GPU**: `NVIDIA GeForce RTX 4080 SUPER` (`compute_cap 8.9`, `16376 MiB`, driver `621.47`)
- **`nvcuda.dll`**: Present (`C:\Windows\System32\nvcuda.dll`)
- **`nvrtc64*.dll` / CUDA Toolkit / `nvcc`**: **Not installed** on this PC (`C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA` absent)
- **OpenCL engine**: `decal-lab-engine v0.4.0` loads `OpenCL.dll` dynamically (`wg=32/32`, `subgroups=off`, `mip1_mip2_l2=on`, `nv_opt=on`).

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

## Acceptance Criteria / Gates

- Zero build-time GPU SDK requirement (`nvcuda.dll` + `nvrtc64_*.dll` loaded dynamically via `LoadLibraryA`, matching `opencl_ffi.rs`).
- Graceful fallback to OpenCL if `nvcuda.dll` or `nvrtc64_*.dll` is missing.
- Parity check against OpenCL on identical seed & image (`1800×1800` and `2560×1440`): `PSNR`, `ΔE`, `edge_psnr` within tolerance.
- Every kernel enqueue respects the `< 50 ms` TDR chunk budget.
- Constitution amendment updated in `.specify/memory/constitution.md` before adopting CUDA as default on NVIDIA.
