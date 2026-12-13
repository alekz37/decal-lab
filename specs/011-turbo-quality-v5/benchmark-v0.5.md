# Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)

Comparison between the **v0.4 baseline** (`turbo-v04-baseline.exe`, captured from `bin/forza-painter-turbo.exe` prior to `011-turbo-quality-v5`) and the **v0.5 release** (`bin/forza-painter-turbo.exe`) using preset `config/settings/turbo/3. Turbo Balanced - recommended default.ini` across synthetic (`bench_generators.py`) and real HD/4K assets.

> **Note on Phase 2**: Residual-aware 8-ray truncation (`eval_candidates.cl`) was A/B tested and **reverted** during implementation because hard-truncating rays on noisy residuals regressed `scene` (`-0.88 dB`) and `melo_4k` (`-0.07 dB`).

## Per-Workload A/B Results (v0.4 Baseline vs v0.5 Final)

| Workload | Layers (v0.4 → v0.5) | PSNR v0.4 → v0.5 (Δ) | Edge PSNR v0.4 → v0.5 (Δ) | ΔE v0.4 → v0.5 | Time v0.4 → v0.5 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `logo` (`1400x1400`) | `500 → 500` | `33.721 → 33.921 dB` (**+0.200**) | `33.721 → 33.921 dB` (**+0.200**) | `0.602 → 0.567` (**-5.8%**) | `3.82s → 1.63s` |
| `scene` (`1400x1400`) | `500 → 500` | `28.393 → 28.570 dB` (**+0.177**) | `24.357 → 24.396 dB` (**+0.039**) | `3.881 → 3.828` (**-1.4%**) | `3.39s → 1.25s` |
| `sprite` (`1024x1024`, RGBA) | `361 → 379` | `100.000 → 91.170 dB` (`-8.830`*) | `100.000 → 91.170 dB` | `0.000 → 0.000018` | `1.70s → 0.67s` |
| `logo` (`1400x1400`) | `1800 → 1800` | `53.280 → 54.881 dB` (**+1.601**) | `53.280 → 54.881 dB` (**+1.601**) | `0.072 → 0.063` (**-13.0%**) | `9.38s → 4.03s` |
| `scene` (`1400x1400`) | `1800 → 1800` | `36.180 → 36.211 dB` (**+0.031**) | `30.874 → 30.881 dB` (**+0.007**) | `1.365 → 1.365` (`-0.0%`) | `3.34s → 3.33s` |
| `melo_4k` (`1800x1012`) | `1800 → 1800` | `28.038 → 28.142 dB` (**+0.104**) | `23.327 → 23.470 dB` (**+0.143**) | `4.570 → 4.488` (**-1.8%**) | `4.70s → 5.00s` |
| `albero` (`1355x1800`) | `1800 → 1800` | `22.551 → 22.623 dB` (**+0.072**) | `18.681 → 18.696 dB` (**+0.015**) | `8.693 → 8.612` (**-0.9%**) | `4.60s → 4.08s` |
| `capannelle2` (`1799x1800`) | `1800 → 1800` | `23.610 → 23.626 dB` (**+0.016**) | `19.278 → 19.285 dB` (**+0.007**) | `4.807 → 4.769` (**-0.8%**) | `6.62s → 6.30s` |

\* `sprite`: RMSE `0.007` (1 subpixel quantization offset from `oklab_to_rgb255` roundtrip on opaque solid solve — investigated in post-implementation bug hunt).

## Phase-by-Phase Incremental Overhead

Measured on the same current codebase (Phase 1 → Phase 1+3 → Phase 1+3+4):
- **Phase 3 (Multi-Layer Post-Pass Color Polish)**: `+10–30 ms` total per 1800-layer run (`melo_4k`: `4.97s → 4.98s`, `albero`: `4.04s → 4.07s`, `capannelle2`: `6.24s → 6.26s`).
- **Phase 4 (Error-Delta Pruning)**: `+20–50 ms` total per 1800-layer run (`logo 1800`: `3.98s → 4.03s`, boosting PSNR from `53.628 dB` to `54.881 dB`).

## Verification Gates

- `cargo test --manifest-path engine/Cargo.toml`: **33 passed, 0 failed**.
- `cargo build --release --manifest-path engine/Cargo.toml`: **0 errors, 0 warnings**.
- `.venv/Scripts/python.exe -m pytest -q`: **335 passed, 0 failed**.
