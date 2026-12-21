# decal-lab Constitution

## Core Principles

### I. Single Native GPU Engine & FH6 Compatibility
The sole generation engine is the native Rust binary `decal-lab-engine.exe` (Windows-only), supporting OpenCL as the portable default backend and an optional runtime-loaded CUDA/NVRTC backend for NVIDIA GPUs (`-backend auto|opencl|cuda`). All outputs MUST maintain exact CLI, INI, JSON schema, `-resume` prefix immutability, and Forza Horizon 6 rotated-ellipse rasterization conventions (`cv2.ellipse` with `(-90 + rot_deg)` and `(h, w)` axes).

### II. Windows-Only Native Rust Direction (`egui` / `eframe`)
The project targets **Windows** exclusively and is migrating incrementally from Python + `pywebview`/WebView2 to a **100% native Rust** application using `egui`/`eframe` inside a Cargo workspace (`engine/` + `ui/`), with zero browser runtime and minimal binary/RAM footprint while preserving 100% of existing features (all 7 tabs, 5 interactive canvases/modals, and full CJK/RTL + IME text support).

### III. Objective Benchmarks & Gated Progression
Every performance claim (engine speed/quality, binary size, idle RAM, startup time) MUST be backed by reproducible measurements on the same hardware (`tests/benchmarks/bench_generators.py` for engine metrics; PowerShell `Stopwatch` / `Get-Process` for app footprint).

### IV. Test-First & Contract Verification
Rust unit tests (`cargo test --workspace`) and Python contract tests (`pytest`) MUST verify CLI argument parsing, INI handling, JSON schema validity, rotated-ellipse pixel parity, `-resume` prefix immutability, and stdout ETA log lines throughout the migration.

### V. Standalone Portability & TDR Safety
Native binaries MUST load `OpenCL.dll` (and optionally `nvcuda.dll` + `nvrtc64_*.dll`) dynamically at runtime with zero build-time GPU SDK dependencies, compile to portable `.exe` binaries with embedded single-source `.cl` + `cuda_compat.cuh` kernels, gracefully fall back to OpenCL when CUDA/NVRTC is unavailable, and chunk GPU dispatches under `< 50 ms` per enqueue to prevent Windows TDR resets.

## Development Workflow
- Follow GitHub Spec Kit artifacts in `specs/<feature>/` (`spec.md`, `plan.md`, `tasks.md`).
- Keep `graphify-out/` synchronized with `graphify update .` after structural changes.

**Version**: 2.1.0 | **Ratified**: 2026-12-04 | **Last Amended**: 2026-12-21
