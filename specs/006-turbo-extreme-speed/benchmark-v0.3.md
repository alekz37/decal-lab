# Benchmark Report: `006-turbo-extreme-speed` (v0.3)

**Date**: 2026-12-12  
**Hardware**: NVIDIA GeForce RTX 4080 SUPER (80 CU, 16375 MB VRAM, OpenCL)  
**Binary**: `bin/forza-painter-turbo.exe`

---

## 1. Synthetic Benchmark Suite (`tests/benchmarks/bench_generators.py`)

Settings profile: `config/settings/c. balanced - good quality and speed.ini` (`maxResolution=1400`, `randomSamples=120000`, `mutatedSamples=5000`, `shapeMode=dynamic`, `seed=12345`).

### 500-Layer Comparison

| Image | Before Time | After Time | Speedup | Before PSNR / ΔE | After PSNR / ΔE |
| --- | ---: | ---: | ---: | ---: | ---: |
| `bench_logo` (`1400×1400`) | `3.17 s` (`6.34 ms/L`) | **`0.87 s`** (`1.74 ms/L`) | **3.64×** | `24.92 dB` / `2.06` | `24.31 dB` / `2.32` |
| `bench_scene` (`1400×1400`) | `3.46 s` (`6.91 ms/L`) | **`0.83 s`** (`1.65 ms/L`) | **4.17×** | `26.50 dB` / `5.03` | `25.32 dB` / `6.16` |
| `bench_sprite` (`1024×1024` alpha) | `3.13 s` (`6.26 ms/L`) | **`0.87 s`** (`1.74 ms/L`) | **3.60×** | `33.36 dB` / `0.22` | **`34.49 dB`** / **`0.15`** |

### Full 1800-Layer Comparison (`c. balanced`)

| Image | Before Time | After Time | Speedup | Before PSNR / RMSE / ΔE | After PSNR / RMSE / ΔE |
| --- | ---: | ---: | ---: | ---: | ---: |
| `bench_logo` (`1400×1400`) | `10.60 s` (`5.89 ms/L`) | **`2.53 s`** (`1.41 ms/L`) | **4.19×** | `26.97 dB` / `11.44` / `0.83` | **`29.32 dB` (+2.35 dB)** / **`8.72`** / **`0.53`** |
| `bench_scene` (`1400×1400`) | `11.43 s` (`6.35 ms/L`) | **`2.05 s`** (`1.14 ms/L`) | **5.57×** | `29.23 dB` / `8.81` / `2.90` | **`30.43 dB` (+1.20 dB)** / **`7.67`** / **`2.38`** |

---

## 2. High-Detail Real Asset (`image/png/melo 4k.png`)

| Preset | Before Time | After Time | Speedup |
| --- | ---: | ---: | ---: |
| `2. Turbo Balanced - recommended default.ini` (1800 layers, `1600×900`) | `6011 ms` (`6.01 s`) | **`1909 ms` (`1.91 s`)** | **3.15×** |
| `5. Turbo Ultra - fine detail and edges.ini` (first 500 layers, `2560×1439`) | `11391 ms` (`11.39 s`) | **`2969 ms` (`2.97 s`)** | **3.84×** |

---

## 3. Verification Summary

- `cargo test --manifest-path engine\Cargo.toml`: **14/14 passed**
- `pytest tests/test_turbo_engine_contract.py tests/test_new_primitives.py tests/test_turbo_transparency.py -v`: **34/34 passed**
- `pytest -q` (full test suite): **256/256 passed**
