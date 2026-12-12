# Feature Specification: Turbo Intelligence v4 (`008-turbo-intelligence-v4`)

**Feature Branch**: `main`  
**Status**: Implementing

## Summary

Upgrade `forza-painter-turbo` shape selection intelligence, color/opacity optimization, primitive geometry vocabulary, and layer-budget utilization across all three phases:

1. **Phase 1 — Core Geometric & Perceptual Intelligence**:
   - **Multi-Scale Di Zenzo Color Structure Tensor**: Compute 3-channel Oklab `(L, A, B)` structure tensor (`Jxx, Jxy, Jyy`) at fine and coarse scales, producing tangent orientation $\theta$, gradient energy, and local anisotropy/coherence $C \in [0, 1]$.
   - **Cooperative Smart Residual Proposals**: Use idle workgroup threads during candidate generation for sub-cell peak snapping (max residual error) and 8-ray color-coherence marching to propose aligned centers, lengths, widths, rotations, and shape-class hints.
   - **Continuous 10-Level Oklab Opacity & Color Solver**: Replace 4-level screening alpha with 10-level alpha `{16, 32, 52, 76, 104, 136, 172, 208, 236, 255}` + 2-step local refinement, true `S_e0` variance-normalized screening score, Oklab-exact optimal color solver in `hill_climb.cl`, and multi-alpha verification in `eval_exact_batch`.
   - **Per-Primitive Adaptive Bandit**: Replace single `rect_ema` with a 10-primitive × 2-coherence-bin adaptive EMA bandit with exploration floor.
   - **Deterministic Compass Polish & Fair Primitive Swapping**: Oriented 4-way (`0/90/180/270°`) primitive swaps with centroid compensation, plus deterministic `±1px / ±1° / single-edge` probes in fine hill-climb rounds and lower alpha floor (`12..255`).
2. **Phase 2 — New Solid FH6 Primitives, Contribution Pruning & Post-Pass Polish**:
   - **4 New Native Solid Primitives (`Primitives`, page 0)**:
     - `64` (`RIGHT_TRIANGLE`, `0x0068` / `1048680`)
     - `65` (`QUARTER_CIRCLE`, `0x0082` / `1048706`)
     - `66` (`CONCAVE_CORNER`, `0x008A` / `1048714`)
     - `67` (`QUARTER_ARC`, `0x0081` / `1048705`)
   - **Contribution-Threshold Occlusion Pruning**: Compute per-layer transmittance-weighted visible contribution and recycle low-impact/occluded layers (`index >= resume_prefix_len`) at `50%`, `75%`, `90%` progress.
   - **Progressive Perceptual Weighting**: Ramp effective perceptual weight across early/mid/late stages (`0.35x -> 0.70x -> 1.00x`).
   - **Post-Pass In-Place Color & Opacity Polish**: Exact unoccluded-top-layer leave-one-out `(r, g, b, a)` re-optimization verified strictly non-regressing before final JSON write (`index >= resume_prefix_len`).
3. **Phase 3 — Soft Gradient Primitives & Native FH6 Skew**:
   - **2 Soft Gradient Primitives (`Gradient_Shapes`, page 0)**:
     - `68` (`RADIAL_GRADIENT`, `0x00E4` / `1048804`, `m = clamp(1 - r, 0, 1)`)
     - `69` (`LINEAR_GRADIENT`, `0x00D5` / `1048789`, `m = clamp(0.5 * (1 - v), 0, 1)`)
   - **Native FH6 Skew (`0x70`)**: Optional 6th element `data[5]` (`skew in [-0.85, 0.85]`) emitted only when `abs(skew) >= 0.005`, enabled via `enableSkew` / `-enable-skew`.

## Compatibility & Hard Gates

- **Drop-In Compatibility**: Legacy `.ini`, `-resume`, stdout ETA logs, and `forza-painter-geometrize-go.exe` remain intact.
- **`-resume` Prefix Immutability**: Pruning and post-pass polish strictly never modify or remove `index < resume_prefix_len`.
- **Gate 1 Parity**: Every new primitive (`64..69`) and skewed shape must pass Gate 1 parity (`IoU >= 0.93`, `PSNR >= 25.0 dB` against FH6 meshes / `Gradient_Shapes` PNGs).
- **TDR Safety**: All OpenCL dispatches stay bounded (`< 50 ms`).
