# Feature Specification: Turbo Extreme Speed (`006-turbo-extreme-speed`)

**Feature Branch**: `006-turbo-extreme-speed`  
**Status**: In Progress

## Summary

Deliver a **3×–6× speedup** on `Turbo Balanced` and **4×–10× speedup** on `Turbo Ultra` / `Turbo Master` while preserving equal or better visual reconstruction quality (PSNR / RMSE / DeltaE) and maintaining full drop-in compatibility with Forza Horizon 6, `-resume`, and the legacy fallback engine.

## Constitution & Compatibility Invariants

- **Drop-In Compatibility (Principle I)**: CLI flags, INI keys, JSON schema (`shapes` array with `type`, `data`, `color`, `score`), stdout progress/ETA log lines, and FH6 shape rasterization conventions remain 100% compatible.
- **Non-Destructive Legacy Fallback (Principle II)**: `bin/forza-painter-geometrize-go.exe` remains untouched.
- **Objective Benchmarks & Gated Progression (Principle III)**: All speedups are measured with `tests/benchmarks/bench_generators.py` and controlled CLI benchmarks on the same hardware (`>= 3×` speedup with PSNR within `±0.3 dB`).
- **Test-First & Contract Verification (Principle IV)**: `cargo test`, `pytest tests/test_turbo_engine_contract.py`, and full `pytest` suite pass with `-resume` prefix immutability and Gate 1 pixel parity intact.
- **Standalone Portability & TDR Safety (Principle V)**: Dynamic `OpenCL.dll` loading, embedded `.cl` kernels, OpenCL binary disk cache with graceful source fallback, and `< 50 ms` chunked kernel dispatches.

## Scope

1. **OpenCL Fast Math & `float4` VRAM Packing**:
   - Interpolated 257-entry `SRGB_TO_LIN_LUT` and bit-hack + Newton/Halley `fast_cbrt` eliminating per-pixel `native_powr` SFU stalls.
   - `float4` packing for `target_lab` (`.w` = `+weight` or `-trans_penalty`), `canvas_lab` (`.w` = precomputed `weighted_e0`), and `canvas_rgb` (128-bit coalesced loads/stores).
   - GPU-side `downsample_canvas_preview` kernel eliminating full-res PCIe transfers on preview updates.
2. **Single-Pass Algebraic Screening & Hill-Climb Optimization**:
   - Single-pass Oklab quadratic error screening in `eval_candidates.cl` with inverse Oklab color solver in `lid == 0` (zero per-pixel `rgb255_to_oklab`, zero `canvas_rgb` reads).
   - Configurable `chunk_size` in `reduce_best_per_chunk` (reducing readback to `<= 512` diverse candidates).
   - Progressive `max_px` cap and precomputed `canvas_lab.w` in `hill_climb.cl`.
3. **Rust Host & Pipeline Optimizations**:
   - OpenCL binary cache (`clCreateProgramWithBinary` / `clGetProgramInfo`) in temp directory.
   - Vendor-aware `EVAL_WG_SIZE` (`32` on NVIDIA, `64` on others).
   - One-time invariant `clSetKernelArg` binding, adaptive `launch_chunk`, tapered hill-climb rounds, adaptive `hill_climb_pad`, and auto `batchK` up to `12`.
   - Zero-copy streaming `serde_json::to_writer` via `BufWriter` in `json_io.rs`.
4. **Python UI IPC Throttling**:
   - Reduce `GENERATOR_POLL_SLEEP_SECONDS` to `0.05` and throttle per-layer `progress`/`log` WebView2 IPC emissions to `10 Hz`.
   - Recognize triangle and half-circle progress lines in `_friendly_generator_line`.
