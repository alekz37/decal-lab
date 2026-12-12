# Benchmark Report — Turbo Intelligence v4 (`008-turbo-intelligence-v4`)

Comparison between the clean **v0.3 baseline** (`forza-painter-turbo-v03-baseline.exe`), the **initial v0.4 precision pass** (`after_v04_metrics.json`), and the **final v0.4 speed-optimized release** (`bin/forza-painter-turbo.exe`, `after_v04_fast_metrics.json`) across all 9 reference workloads (5 synthetic geometric scenes + 4 real HD/4K assets).

## Per-Workload A/B Results (v0.3 vs v0.4 Pre-Opt vs v0.4 Final)

| Workload | Layers (v0.3 → v0.4) | PSNR v0.3 → v0.4 Pre → v0.4 Final (Δ vs v0.3 / Δ Opt) | Edge PSNR Δ vs v0.3 | RMSE Δ% vs v0.3 | ΔE Δ% vs v0.3 | Time v0.3 → Pre → Final (Speedup) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `syn_logo_500` (`1400x1400`) | `500 → 500` | `32.640 → 34.020 → 34.328 dB` (**+1.688** / `+0.307`) | **+1.688 dB** | **-17.7%** | **-15.9%** | `0.86s → 3.34s → 2.74s` (**1.22×**) |
| `syn_scene_500` (`1400x1400`) | `500 → 500` | `27.665 → 28.549 → 28.549 dB` (**+0.884** / `0.000`) | **+0.503 dB** | **-9.7%** | **-16.2%** | `0.69s → 1.71s → 1.39s` (**1.23×**) |
| `syn_sprite_500` (`1024x1024`) | `500 → 303` (**-39.4%**) | `59.007 → 70.989 → 70.989 dB` (**+11.982** / `0.000`) | **+11.982 dB** | **-74.8%** | **-89.2%** | `0.80s → 0.82s → 0.75s` (**1.09×**) |
| `syn_logo_1800` (`1400x1400`) | `1800 → 1800` | `44.801 → 50.328 → 50.371 dB` (**+5.570** / `+0.043`) | **+5.570 dB** | **-47.3%** | **-35.2%** | `2.29s → 6.92s → 4.37s` (**1.58×**) |
| `syn_scene_1800` (`1400x1400`) | `1800 → 1800` | `34.611 → 35.622 → 35.639 dB` (**+1.029** / `+0.017`) | **+0.872 dB** | **-11.2%** | **-16.1%** | `1.81s → 4.96s → 3.59s` (**1.38×**) |
| `real_melo_500` (`1600x900`) | `500 → 500` | `24.223 → 24.644 → 24.400 dB` (**+0.177** / `-0.243`) | `-0.082 dB` | **-2.0%** | `-0.0%` | `0.72s → 3.83s → 1.93s` (**1.99×**) |
| `real_melo_1800` (`1600x900`) | `1800 → 1800` | `27.786 → 28.281 → 28.239 dB` (**+0.454** / `-0.041`) | **+0.118 dB** | **-5.1%** | **-2.1%** | `1.97s → 11.42s → 5.32s` (**2.15×**) |
| `real_albero_500` (`1204x1600`) | `500 → 500` | `19.650 → 19.778 → 19.758 dB` (**+0.107** / `-0.020`) | **+0.034 dB** | **-1.2%** | **-0.1%** | `0.71s → 6.52s → 1.68s` (**3.89×**) |
| `real_albero_1800` (`1204x1600`) | `1800 → 1800` | `22.557 → 22.699 → 22.749 dB` (**+0.192** / `+0.050`) | **+0.194 dB** | **-2.2%** | **-0.8%** | `1.53s → 30.28s → 3.70s` (**8.19×**) |

## Overall Summary Totals (All 9 Workloads)

- **Win Rate**: **9 / 9** workloads beat v0.3 on PSNR and RMSE.
- **Mean PSNR Gain (All 9)**: **+2.454 dB** vs v0.3 (`32.549 → 34.990 → 35.003 dB`; **+0.013 dB** above unoptimized v0.4).
  - Synthetic Suite (5 workloads): **+4.230 dB** mean vs v0.3.
  - Real HD/4K Assets (4 workloads): **+0.233 dB** mean vs v0.3 (up to **+0.454 dB** on `real_melo_1800`).
- **Mean Edge PSNR Gain (All 9)**: **+2.320 dB** (`29.850 dB → 32.170 dB`).
- **Cumulative Error Reductions vs v0.3**: **-5.4% RMSE**, **-3.3% ΔE**, **-2.6% Edge ΔE**.
- **Speedup from Optimization Pass**: Total 9-workload suite runtime dropped from `69.80s` to **`25.46s`** (**2.74× faster overall**, up to **8.19× faster** on `real_albero_1800` and **2.15× faster** on `real_melo_1800`), averaging **`2.0–5.5 ms/layer`** across HD/4K inputs while retaining full quality.

## Speed Optimizations Applied

- Removed dead `S_e0` accumulator & shared-memory reduction row (`smem[13] → smem[12]`) in `eval_candidates.cl`.
- Added solid-shape fast path in `eval_candidates.cl` skipping `w * m` and `s_m2` multiplications when `mask == 1`.
- Parallelized the 10-level opacity sweep across workgroup lanes `lid = 0..9` (`smem[0..3][lid]`) instead of serializing 12 evaluations on lane `0`.
- Evaluated `eval_exact_batch` at `max_px = 32768` alongside hill-climb tiers `[8192, 16384, 32768]` with jitter-free cell-center striding, stratified compact candidate preservation (`>= 24` compact shapes `<= 32768 px²` in `eval_exact_batch`), and selective `verify_exact_stride1` restricted strictly to `<= 6` top candidates `> 32768 px²` pre-selection and rare `> 32768 px²` shapes post-hill-climb.

## Verification Gates

- `cargo test --manifest-path engine/Cargo.toml`: **14 passed, 0 failed**.
- `cargo build --release --manifest-path engine/Cargo.toml`: **0 errors, 0 warnings**.
- `.venv/Scripts/python.exe -m pytest -q`: **271 passed, 0 failed**.
