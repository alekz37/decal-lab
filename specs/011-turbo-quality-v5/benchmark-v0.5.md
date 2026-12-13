# Benchmark Report — Turbo Quality v5 (`011-turbo-quality-v5`)

Comparison between the **v0.4 baseline** (`turbo-v04-baseline.exe`, captured from `bin/forza-painter-turbo.exe` prior to `011-turbo-quality-v5`) and the **v0.5 post-fix release** (`bin/forza-painter-turbo.exe`, after resolving BUG-1 through BUG-6) using preset `config/settings/turbo/3. Turbo Balanced - recommended default.ini` across synthetic (`bench_generators.py`) and real HD/4K assets.

> **Note on Phase 2**: Residual-aware 8-ray truncation (`eval_candidates.cl`) was A/B tested and **reverted** during implementation because hard-truncating rays on noisy residuals regressed `scene` (`-0.88 dB`) and `melo_4k` (`-0.07 dB`).

## Per-Workload A/B Results (v0.4 Baseline vs v0.5 Post-Fix)

| Workload | Layers (v0.4 → v0.5) | PSNR v0.4 → v0.5 (Δ) | Edge PSNR v0.4 → v0.5 (Δ) | ΔE v0.4 → v0.5 | Time v0.4 → v0.5 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `logo` (`1400x1400`) | `500 → 500` | `33.721 → 33.921 dB` (**+0.200**) | `33.721 → 33.921 dB` (**+0.200**) | `0.602 → 0.567` (**-5.8%**) | `3.82s → 1.61s` |
| `scene` (`1400x1400`) | `500 → 500` | `28.393 → 28.570 dB` (**+0.177**) | `24.357 → 24.396 dB` (**+0.039**) | `3.881 → 3.828` (**-1.4%**) | `3.39s → 1.23s` |
| `sprite` (`1024x1024`, RGBA) | `361 → 379` | `100.000 → 91.170 dB` (`-8.830`*) | `100.000 → 91.170 dB` | `0.000 → 0.000018` | `1.70s → 0.65s` |
| `logo` (`1400x1400`) | `1800 → 1800` | `53.280 → 53.628 dB` (**+0.348**) | `53.280 → 53.628 dB` (**+0.348**) | `0.072 → 0.063` (**-12.5%**) | `9.38s → 3.95s` |
| `scene` (`1400x1400`) | `1800 → 1800` | `36.180 → 36.194 dB` (**+0.014**) | `30.874 → 30.875 dB` (**+0.001**) | `1.365 → 1.372` (`+0.5%`) | `3.34s → 3.30s` |
| `melo_4k` (`1800x1012`) | `1800 → 1800` | `28.038 → 28.143 dB` (**+0.105**) | `23.327 → 23.470 dB` (**+0.143**) | `4.570 → 4.488` (**-1.8%**) | `4.70s → 4.95s` |
| `albero` (`1355x1800`) | `1800 → 1800` | `22.551 → 22.623 dB` (**+0.072**) | `18.681 → 18.696 dB` (**+0.015**) | `8.693 → 8.612` (**-0.9%**) | `4.60s → 4.03s` |
| `capannelle2` (`1799x1800`) | `1800 → 1800` | `23.610 → 23.626 dB` (**+0.016**) | `19.278 → 19.285 dB` (**+0.007**) | `4.807 → 4.769` (**-0.8%**) | `6.62s → 6.20s` |

\* `sprite`: RMSE `0.007`, DeltaE `0.000018` (1-subpixel early-stop trajectory difference).

## Post-Fix Hardening Applied (BUG-1 through BUG-6)

- **BUG-1 & BUG-3 & BUG-6 (`rasterize.cl`, `gpu_engine.rs`)**: `compute_top_contributors_map` always records slot 0 topmost hit (`ti.x`), `compute_layer_removal_deltas` checks `s_i` bounds (`< num_shapes`, `< 65535`), rejects opaque solids and any layer with contributors above it (`ti.y/z/w`), and requires `>= 75%` `expected_vis_px` coverage.
- **BUG-2 (`common.cl`, `hill_climb.cl`)**: `pow(c, 1.0f / 2.4f)` in `linear_to_srgb_c` and direct `tl.xyz` accumulation for `solid_opaque` in `hill_climb.cl`.
- **BUG-4 (`main.rs`)**: Seeded weak-pruning overlap check with `is_low_impact` bboxes and added global canvas error rollback guard after weak pruning.
- **BUG-5 (`rasterize.cl`, `gpu_engine.rs`)**: Compressed Top-4 contributor buffers from `int4 + float4` (32 B/px) to `ushort4 + uchar4` (12 B/px, -62.5% VRAM).

## Verification Gates

- `cargo test --manifest-path engine/Cargo.toml`: **33 passed, 0 failed**.
- `cargo build --release --manifest-path engine/Cargo.toml`: **0 errors, 0 warnings**.
- `.venv/Scripts/python.exe -m pytest -q`: **335 passed, 0 failed**.
