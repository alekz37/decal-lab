<h1 align="center">Forza Painter FH6</h1>

<p align="center">
  <strong>Native GPU (Rust + OpenCL) image-to-vinyl generator, interactive studio tools, and Forza Horizon 6 Vinyl Group importer for Windows.</strong>
</p>

<p align="center">
  <code>Windows</code> · <code>Forza Horizon 6</code> · <code>Rust + OpenCL GPU</code> · <code>egui Native UI (in progress)</code>
</p>

---

**Forza Painter FH6** converts PNG, JPG, and BMP images—as well as multi-script Unicode text and pixel art—into Forza Horizon 6 Vinyl Group layers and writes them directly into the active FH6 Vinyl Group Editor.

## Features

- **Native Rust + OpenCL GPU Engine (`forza-painter-engine.exe`)**:
  - 100% VRAM-resident pipeline with on-GPU `PCG32` RNG and prefix-sum CDF importance sampling (`80%` error-weighted + `20%` exploration).
  - Sobel edge-aligned sampling, perceptual edge/saliency pixel weighting (`perceptualWeight`), multi-round hill-climbing with Oklab micro-polish, disjoint spatial batching (`batchK`), atomic GPU occlusion culling, and distance-weighted alpha contour protection.
  - Loads `OpenCL.dll` dynamically at runtime (zero build-time GPU SDK dependencies), chunks dispatches under `< 50 ms` to avoid Windows TDR resets, writes previews asynchronously, and supports `-resume` checkpoints and `-batch-manifest` multi-job runs.
- **Dynamic Multi-Shape Primitives**:
  - Automatically selects the optimal primitive per layer (`dynamic`) or locks to `ellipses`, `rectangles`, `triangles`, `semicircles`, `right_triangles`, `quarter_circles`, `concave_corners`, `quarter_arcs`, or soft `gradients`, with optional native FH6 shape skew.
- **Subject Focus**:
  - Automatic or manual subject-mask detection (`CV` / `ONNX`) with interactive brush/rectangle/ellipse mask editor, feathering, inversion, and separate `subject_detail` / `bg_detail` weighting.
- **Region Paint**:
  - Interactive polygon region selector for targeted multi-pass generation with checkpoints, restore, and quality profiles.
- **Draw Studio**:
  - Built-in raster drawing canvas with brush, eraser, shapes, color swatches, reference image overlay, undo/redo history, and direct queue export.
- **Text Vinyl (Multi-Script CJK / RTL)**:
  - Converts Latin, Hanzi, Hiragana/Katakana, Hangul, and RTL text into FH6 vinyl layers with system font discovery, glyph coverage checks, font previews, layer-count estimation, and presets.
- **In-Game Preview & Direct FH6 Memory Import / Full-Shape Export**:
  - Interactive pan/zoom preview matching FH6 vinyl coordinates and bounds, automatic memory address detection, direct layer import into `forzahorizon6.exe`, and full-shape export/reporting.

## Presets (`config/settings/`)

| Preset | Output Layers | Max Resolution | Random Samples | `batchK` | `shapeMode` | Use Case |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| **1. Draft** | `800` | `1024 px` | `32,768` | `0` (auto) | `dynamic` | Fast composition preview (pruning & polish off) |
| **2. Compact** | `1200` | `1600 px` | `80,000` | `4` | `dynamic` | Conserve layers for logos & multi-group liveries |
| **3. Balanced** | `1800` | `1800 px` | `112,000` | `0` (auto) | `dynamic` | Recommended default |
| **4. High** | `2400` | `2048 px` | `160,000` | `4` | `dynamic` | Crisp final export |
| **5. Ultra** | `2800` | `2560 px` | `212,000` | `2` | `dynamic` | Fine detail (anime, portraits, fine art) |
| **6. Master** | `2950` | `3000 px` | `262,144` | `1` (sequential) | `dynamic` | Maximum quality with 50-layer headroom under FH6's 3000-layer cap |

Custom overrides and user-saved presets are stored in `config/settings/`.

## Quick Start

1. Run `start_app.bat` (or launch the built executable in `bin/` / `dist/`). Run as **Administrator** if Windows blocks process memory access during FH6 import or export.
2. In Forza Horizon 6, open **Create Vinyl Group / Vinyl Group Editor**, place a plain white circle/sphere template, and **Ungroup** it. Note the exact layer count shown in-game.
3. On the **Generate JSON** tab, add PNG/JPG/BMP images (file picker or drag & drop), pick a preset or customize parameters, select a GPU if needed, and start generation.
4. Switch to **Import**, select `forzahorizon6.exe`, enter the exact template layer count, and import your generated JSON.

## Architecture & Native Rust Roadmap

The repository is structured as a Windows-only Cargo workspace moving incrementally toward a 100% native Rust application with minimal disk footprint, RAM usage, and startup latency:

- **`engine/`** (`forza-painter-engine.exe`): Native Rust + OpenCL GPU generator engine with embedded `.cl` kernels (`engine/kernels/`).
- **`ui/`** (`forza-painter-ui.exe`): Native Rust desktop UI built with **`egui` / `eframe`** (zero browser/WebView2 runtime).
  - *Milestone 1 (current)*: Native workspace, Header, 7-tab shell, live **Generate JSON** workflow, collapsible progress/log footer, OS drag & drop, native Win32 file dialogs (`rfd`), communicating with the existing Python backend over a thin JSON-RPC stdio bridge (`src/ui_bridge/rpc_server.py`).
  - *Milestone 2 (planned)*: Migrate remaining tabs (`Import`, `Region Paint`, `Draw`, `Text` with CJK/RTL + IME, `Export`, `Tutorial`) and interactive modals/canvases (`Crop`, `Subject Mask`, `In-Game Preview`, `Save Preset`, `Update`).
  - *Milestone 3 (planned)*: Port remaining Python modules (image preprocessing, FH6 Win32 memory I/O, text/region pipelines) into Rust to eliminate Python and OpenCV completely.
- **`src/`**: Existing Python application logic, FH6 memory import/export, text/region pipelines, and current web UI (`src/webui/`).

## Building from Source & Testing

### Prerequisites
- Windows 10/11 (x64)
- Rust toolchain (`cargo` / `rustc`)
- Python 3.10+ (for the Python backend and tests while the migration is in progress)

### Build Rust Workspace (`engine` + `ui`)
```powershell
cargo build --release --workspace
Copy-Item target\release\forza-painter-engine.exe bin\forza-painter-engine.exe -Force
```

### Run Tests
```powershell
# Rust unit tests (engine + ui)
cargo test --workspace

# Python unit & contract tests
.\.venv\Scripts\pytest.exe -q
```

### Run Native Rust UI Prototype
```powershell
# Connected to the Python backend via JSON-RPC stdio
.\target\release\forza-painter-ui.exe

# Pure UI startup / memory benchmark (no Python sidecar)
.\target\release\forza-painter-ui.exe --standalone
```

### Run Existing WebView2 App
```powershell
.\.venv\Scripts\python.exe src\app.py
```

## License

See [LICENSE](LICENSE) and [LICENSE.custom-importer](LICENSE.custom-importer).
