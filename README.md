<h1 align="center">Decal Lab</h1>

<p align="center">
  Native Windows image-to-vinyl generator, studio editor, and Vinyl Group importer for Forza Horizon 5 &amp; 6, built in Rust and OpenCL.
</p>

<p align="center">
  <code>Windows x64</code> · <code>Forza Horizon 5 / 6</code> · <code>Rust</code> · <code>OpenCL GPU</code> · <code>egui / eframe</code>
</p>

---

**Decal Lab** converts PNG, JPG, and BMP images—along with text and freehand drawings—into Forza Horizon 5 &amp; 6 Vinyl Group layers and writes them directly into the active Vinyl Group Editor.

This is an independent repository based on [`bvzrays/forza-painter-fh6`](https://github.com/bvzrays/forza-painter-fh6). It keeps the same core goal and JSON/FH6 compatibility, rebuilt as a standalone Rust workspace with a native desktop UI instead of the Python + WebView2 stack, and introduces a brand-new vinyl generation engine written in Rust + OpenCL to significantly boost performance.

## Screenshots

<p align="center">
  <img src="docs/screenshots/decal-lab-app.png" alt="Decal Lab — Main Interface (Auto GPU)" width="100%" />
</p>

## Features

- **Native Rust + OpenCL GPU Engine (`decal-lab-engine.exe`)**
  - VRAM-resident pipeline with on-GPU `PCG32` RNG and prefix-sum CDF importance sampling.
  - Sobel edge-aligned sampling, perceptual weighting, multi-round hill-climbing with Oklab color polish, disjoint spatial batching (`batchK`), GPU occlusion culling, and alpha contour protection.
  - Dynamically loads `OpenCL.dll` at runtime (no GPU SDK needed to build), chunks dispatches to avoid Windows TDR resets, saves previews asynchronously, and supports `-resume` checkpoints and `-batch-manifest` multi-job runs.
- **Dynamic Multi-Shape Primitives**
  - Selects the best primitive per layer (`dynamic`) or locks to `ellipses`, `rectangles`, `triangles`, `semicircles`, `right_triangles`, `quarter_circles`, `concave_corners`, `quarter_arcs`, or soft `gradients`, with optional FH6 shape skew.
- **Subject Focus**
  - Automatic (CV / pure-Rust `tract-onnx` `u2netp.onnx`) or manual subject masking with brush, rectangle, and ellipse tools, feathering, inversion, and separate `subject_detail` / `bg_detail` weighting.
- **Region Paint**
  - Polygon region selection with include/exclude zones for targeted multi-pass generation, non-destructive checkpoints, and rollback.
- **Draw Studio**
  - Built-in raster canvas with brush, eraser, shapes, symmetry, swatches, reference image overlay, undo/redo history, and direct queue export.
- **Text Vinyl (Multi-Script CJK / RTL)**
  - Converts Latin, Hanzi, Hiragana/Katakana, Hangul, and RTL text into FH6 vinyl layers with system font discovery, glyph coverage checks, previews, and layer-budget estimation.
- **In-Game Preview, Direct Import & Full-Shape Export**
  - Interactive pan/zoom preview aligned to FH6 coordinates, Crop Studio, automatic process/address detection, direct memory import into `forzahorizon6.exe`, and full-shape export/reporting.

## Presets (`config/settings/`)

| Preset | Output Layers | Max Resolution | Random Samples | `batchK` | `shapeMode` | Use Case |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| **1. Draft** | `800` | `1024 px` | `32,768` | `0` (auto) | `dynamic` | Fast composition preview |
| **2. Compact** | `1200` | `1600 px` | `80,000` | `4` | `dynamic` | Lower layer count for logos & multi-group liveries |
| **3. Balanced** | `1800` | `1800 px` | `112,000` | `0` (auto) | `dynamic` | Default preset |
| **4. High** | `2400` | `2048 px` | `160,000` | `4` | `dynamic` | Crisp final export |
| **5. Ultra** | `2800` | `2560 px` | `212,000` | `2` | `dynamic` | Fine detail (anime, portraits, illustrations) |
| **6. Master** | `2950` | `3000 px` | `262,144` | `1` (sequential) | `dynamic` | Maximum quality with headroom under FH6's 3000-layer limit |

## Quick Start

1. Launch `decal-lab-ui.exe` (keep `decal-lab-engine.exe` in `bin/` or next to the UI executable). Run as **Administrator** if Windows blocks process memory access during FH6 import or export.
2. In Forza Horizon 6, open **Create Vinyl Group / Vinyl Group Editor**, place a plain white circle/sphere template, and **Ungroup** it. Note the exact layer count shown in-game.
3. In the **Generate JSON** tab, add PNG/JPG/BMP images, choose a preset and GPU if needed, and start generation.
4. In the **Import** tab, select `forzahorizon6.exe`, enter the exact template layer count, and import the generated JSON.

## Architecture

The project is a Windows-only Cargo workspace with three crates:

- **`engine/`** (`decal-lab-engine`): Native Rust + OpenCL GPU generator with embedded `.cl` kernels (`engine/kernels/`).
- **`core/`** (`decal-lab-core`): Shared library for image preprocessing, presets, GPU discovery, subject masking (`tract-onnx`), region painting, text tracing, draw canvas, workspace state, and Win32 FH6 memory I/O.
- **`ui/`** (`decal-lab-ui`): Native desktop interface built with `egui` / `eframe` (`glow` backend), `rfd` native file dialogs, and zero browser/WebView2 dependency.

## Building from Source

### Prerequisites
- Windows 10/11 (x64)
- Rust toolchain (`cargo` / `rustc`)

### Build
```powershell
cargo build --release --workspace
Copy-Item target\release\decal-lab-engine.exe bin\decal-lab-engine.exe -Force
```

### Run
```powershell
.\target\release\decal-lab-ui.exe
```

### Test
```powershell
cargo test --workspace
```

## Credits

This project started from and builds upon the work of:

- **[bvzrays/forza-painter-fh6](https://github.com/bvzrays/forza-painter-fh6)** — original Forza Horizon 6 painter repository.
- **[forza-painter/forza-painter](https://github.com/forza-painter/forza-painter)** — original Forza painter and importer (MIT).
- **[geometrize-lib](https://samcodes.co.uk/)** by Sam Twidale and **[Primitive](https://github.com/fogleman/primitive)** by Michael Fogleman (MIT).
- **forza-painter-geometrize-gpu** by 神龟 (MIT).

## License

See [LICENSE](LICENSE) and [LICENSE.custom-importer](LICENSE.custom-importer).
