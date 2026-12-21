# Tasks: 012-cuda-backend

- [x] T001 Verify GPU hardware (`RTX 4080 SUPER`, `sm_89`), `nvcuda.dll`, and `nvrtc` availability
- [x] T002 Run `DECAL_LAB_PROFILE=1` baseline on RTX 4080 SUPER (`assets/imgs/ayylmao.png`, `3. Balanced`, `-seed 42`)
- [x] T003 Sweep OpenCL `eval_wg_size` / `hc_wg_size` (`32`, `64`, `128`, `256`)
- [x] T004 Set NVIDIA OpenCL default `hc_wg_size = 256.min(max_wg)` in `engine/src/gpu_engine.rs` (`1021.9 ms -> 649.9 ms`, `-36.4%`)
- [x] T005 Document baseline, env findings, and CUDA/NVRTC roadmap in `specs/012-cuda-backend/`
- [ ] T006 Optional: benchmark `__read_only image2d_t` texture sampling in OpenCL on RTX 4080 SUPER
- [ ] T007 Install CUDA Toolkit or bundle `nvrtc64_*.dll` on dev PC
- [ ] T008 Implement `engine/src/cuda_ffi.rs` + `engine/src/cuda_engine.rs` with dynamic loading, PTX cache, `__shfl_down_sync`, `__ldg`, `half2`, CUDA streams
- [ ] T009 Add `-backend auto|opencl|cuda` CLI flag with fallback to OpenCL
- [ ] T010 Run A/B benchmarks (`1800×1800` & `2560×1440`, same seed) and verify `PSNR`, `ΔE`, `edge_psnr`, `< 50 ms`/chunk
- [ ] T011 Amend `.specify/memory/constitution.md` Principles I & V before making CUDA default on NVIDIA
