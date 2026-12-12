<p align="center">
  <img src="https://github.com/user-attachments/assets/d4f48f71-d76e-4ffe-9fb1-0b075d79bf05" alt="forza-painter FH6 Enhanced logo" width="720">
</p>

<h1 align="center">forza-painter FH6 Enhanced</h1>

<p align="center">
  <strong>High-speed native GPU (Rust + OpenCL) image-to-vinyl generator, Liquid Glass desktop UI, and Forza Horizon 6 Vinyl Group importer.</strong>
</p>

<p align="center">
  <code>v2.0.2</code> · <code>Windows</code> · <code>Forza Horizon 6</code> · <code>Rust + OpenCL Turbo GPU</code> · <code>Liquid Glass UI</code> · <code>One-file EXE</code>
</p>

<p align="center">
  Forked from <a href="https://github.com/bvzrays/forza-painter-fh6">bvzrays/forza-painter-fh6</a> ·
  <a href="https://github.com/alekz37/forza-painter-fh6-enhanced/releases">Download Releases</a> ·
  <a href="docs/TURBO_FORK_COMPARISON.md">Turbo Architecture &amp; Benchmarks</a>
</p>

---

**forza-painter FH6 Enhanced** converts PNG, JPG, and BMP images—as well as Unicode text and pixel art—into Forza Horizon 6 Vinyl Group layers and imports them directly into the active FH6 Vinyl Group Editor. Normal users only need the standalone Windows `.exe`—no Python installation, `.venv`, GPU SDK, or manual memory addresses required.

> **Download the EXE:** grab `forza-painter-fh6-enhanced-v2.0.2.exe` from [Releases](https://github.com/alekz37/forza-painter-fh6-enhanced/releases) and run it from a normal writable folder.
> **Upstream & Fork Comparison:** this repository is an enhanced fork of [`bvzrays/forza-painter-fh6`](https://github.com/bvzrays/forza-painter-fh6), introducing the native `forza-painter-turbo.exe` OpenCL engine, dynamic multi-shape primitives, and the Liquid Glass UI while preserving 100% compatibility with FH6 workflows and keeping the legacy `forza-painter-geometrize-go.exe` engine as an automatic fallback. See [docs/TURBO_FORK_COMPARISON.md](docs/TURBO_FORK_COMPARISON.md) for the full technical comparison.

---

## What's New in This Fork

| Component | What This Fork Introduces |
| --- | --- |
| **Native Rust + OpenCL Turbo Engine** (`forza-painter-turbo.exe`) | 100% VRAM-resident pipeline: on-GPU `PCG32` RNG, GPU prefix-sum CDF importance sampling (`80%` error-weighted + `20%` exploration), Sobel edge-aligned sampling, 6-round surgical hill-climb (including Oklab RGB micro-polish), perceptual edge/saliency pixel weighting (`perceptualWeight`), Top-K disjoint spatial batching (up to 8 non-overlapping shapes per step), atomic GPU occlusion culling, and distance-weighted alpha contour protection. Loads `OpenCL.dll` dynamically at runtime (zero SDK dependencies), chunks dispatches under `< 50 ms` (anti-TDR), writes previews asynchronously, and retries locked Windows files (`os error 5`). Legacy `forza-painter-geometrize-go.exe` remains available as a fallback in the UI. |
| **Dynamic Multi-Shape Primitives** | Automatically selects the best primitive per layer (`dynamic`) or locks to `ellipses` (type `16`), `rectangles` (type `2`), `triangles` (type `4`, FH6 `Primitives/3`), or `semicircles` / Half Circles (type `32`, FH6 `Primitives/9`) with full parity across OpenCL kernels, Python/WebUI previews, Region Paint, and FH6 import. |
| **Liquid Glass UI** (`pywebview` + Edge WebView2) | Replaces legacy Tkinter with a dark, modern multi-tab desktop window (**Generate JSON**, **Import**, **Region Paint**, **Text Vinyl**, **Export**, **Tools**), an interactive **In-Game Vinyl Preview Modal**, 6 UI languages, GPU device selector, and parallel multi-image queue. |

---

## Performance Benchmarks (NVIDIA GeForce RTX 4080 SUPER)

Measured with [`tests/benchmarks/bench_generators.py`](tests/benchmarks/bench_generators.py) using the `c. balanced - good quality and speed.ini` profile (`1400×1400` for `logo`/`scene`, `1024×1024` transparent for `sprite`, 500 layers):

| Test / Image | Legacy (`Geometrize-Go`) | Turbo GPU (`forza-painter-turbo`) | Gain vs Legacy |
| --- | --- | --- | --- |
| **`bench_logo`** (`1400×1400`) | `70.36 s` · `28.04 dB` · `ΔE 2.46` | **`1.49 s` · `29.26 dB` · `ΔE 0.82`** | **47.2× faster**, `+1.22 dB PSNR`, `3.0×` lower color error |
| **`bench_scene`** (`1400×1400`) | `65.90 s` · `27.47 dB` · `ΔE 5.71` | **`1.51 s` · `27.48 dB` · `ΔE 4.30`** | **43.6× faster**, `+0.01 dB PSNR`, `25%` lower color error |
| **`bench_sprite`** (`1024×1024` alpha) | `43.19 s` · `32.84 dB` · `ΔE 0.50` | **`1.66 s` · `34.20 dB` · `ΔE 0.18`** | **26.0× faster**, `+1.36 dB PSNR`, `2.8×` lower color error |

- **Full `balanced` preset (1800 layers at `1400×1400`)**: `bench_logo` finishes in **`4.46 s`** (`2.48 ms/layer`, `PSNR = 29.99 dB`, `ΔE = 0.34`) and `bench_scene` in **`4.06 s`** (`2.25 ms/layer`, `PSNR = 32.06 dB`, `ΔE = 1.75`)—compared to ~4 minutes estimated on the legacy engine.
- See [docs/TURBO_FORK_COMPARISON.md](docs/TURBO_FORK_COMPARISON.md) for the complete architecture breakdown and additional measurements.

---

## Quick Start

1. Download `forza-painter-fh6-enhanced-v2.0.2.exe` from [Releases](https://github.com/alekz37/forza-painter-fh6-enhanced/releases). *(Normal users do not need GitHub's `Source code` ZIP.)*
2. Place the `.exe` in a normal writable folder (for example `Desktop\forza-painter-fh6`).
3. Double-click the `.exe` (run as **Administrator** if Windows blocks process memory access during FH6 import).
4. In Forza Horizon 6, open `Create Vinyl Group` / `Vinyl Group Editor`, load a plain white circle/sphere template, and **Ungroup** it. Note the exact layer count shown in-game.
5. In the app, generate your JSON on the **Generate JSON** tab using the `Turbo GPU` engine, switch to **Import**, select `forzahorizon6.exe`, enter the exact template layer count, and click **Import JSON**.

---

## Preview

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/app-import-preview.png" alt="App import page"><br>
      <strong>App import page</strong>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/fh6-template-ready.png" alt="FH6 template ready"><br>
      <strong>Template ready in FH6</strong>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/fh6-import-result.png" alt="FH6 import result"><br>
      <strong>Imported result</strong>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/fh6-car-applied.png" alt="FH6 car applied result"><br>
      <strong>Applied to car</strong>
    </td>
  </tr>
</table>

---

## Turbo Presets (`config/settings/turbo/`)

The fork includes six dedicated Turbo presets tuned for `forza-painter-turbo.exe` alongside the legacy presets in `config/settings/`:

| Preset | Output Layers | Max Resolution | Random Samples | `batchK` | `shapeMode` | Use Case |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| **1. Turbo Draft** | `800` | `1024 px` | `32,768` | `0` (auto) | `dynamic` | Fast composition preview (pruning & polish off) |
| **2. Turbo Compact** | `1200` | `1600 px` | `80,000` | `4` | `dynamic` | Conserve layers for logos & multi-group liveries |
| **3. Turbo Balanced** | `1800` | `1800 px` | `112,000` | `0` (auto) | `dynamic` | Recommended default |
| **4. Turbo High** | `2400` | `2048 px` | `160,000` | `4` | `dynamic` | Crisp final export |
| **5. Turbo Ultra** | `2800` | `2560 px` | `212,000` | `2` | `dynamic` | Fine detail (anime, portraits, fine art) |
| **6. Turbo Master** | `2950` | `3000 px` | `262,144` | `1` (sequential) | `dynamic` | Maximum quality with 50-layer headroom under FH6's 3000-layer cap |

### Custom Settings & Engine Controls
- **`GPU engine`**: switch between **Turbo GPU** (default when `bin/forza-painter-turbo.exe` is present) and **Legacy** (`forza-painter-geometrize-go.exe`).
- **`shapeMode`**: `dynamic` (auto-picks across primitives), `ellipses`, `rectangles`, `triangles`, or `semicircles`.
- **`batchK`**: `0` (auto 1–8 non-overlapping layers/step), `1` (strictly sequential), or `2–16` max batch size.
- **`perceptualWeight`**: controls edge/saliency error weighting in the Turbo OpenCL kernels.
- **`Graphics card` & `Parallel images`**: pin OpenCL execution to a specific GPU or queue multiple images concurrently (`1–4`).

---

## Core Workflows

### Generate JSON
1. Open the **Generate JSON** tab and click **Add images** (or drag and drop PNG/JPG/BMP files).
2. Choose `Turbo GPU` (or `Legacy`) and pick a preset—or enable **Use custom settings** to tune `stopAt`, `maxResolution`, `randomSamples`, `mutatedSamples`, `shapeMode`, `batchK`, and `perceptualWeight`.
3. Optionally select a **Graphics card** and set **Parallel images** when processing a queue.
4. Click **Start generating** and inspect the live preview or open the interactive **In-Game Vinyl Preview Modal** to see how layers look inside FH6 bounds.

Outputs are archived per image and extension in `out/<image stem>/<ext>/`, while source images are backed up to `image/<ext>/`. Always prefer the final `.json` (or highest checkpoint matching your template layer count) for import.

### Import to FH6 & Full-Shape Export
1. Keep FH6 open inside **Vinyl Group Editor** with an **ungrouped** sphere/circle template.
2. On the **Import** tab, click **Refresh**, select `forzahorizon6.exe`, and enter the exact in-game template layer count.
3. Add a `.json` file (or click **Use generated JSON**), leave advanced address fields empty, and click **Import JSON**.
4. **4-layer FH6 boundary rule**: FH6 uses 4 boundary layers to store bounds and cover properly (for example, a 3000-layer template holds up to ~2996 drawable shapes).
5. **Full-shape / Type-code JSONs**: Import auto-detects multi-primitive/type-code JSONs, Kloudy/Fabric handmade JSONs, and Text Vinyl outputs, writing visual fields and the 16-bit shape word (`0x7A`) without touching volatile resource pointers (`0xA8`). After full-shape import, **save and reopen** the vinyl group in FH6 so stale template resources refresh.
6. **Export tab**: read-only export of the currently open editable FH6 vinyl group into type-code JSON.

### Region Paint
Iteratively refine specific areas without wasting layers on already-clean regions:
1. Load an image, pick a profile, verify the **Total budget**, and run **Start First Pass**.
2. Use the **Rectangle** or **Ellipse** tools on the left canvas to draw include regions (red) or toggle **Exclude Mode** (black) to protect areas. Shapes can be moved, resized, and rotated.
3. Click **Paint Selected Region** to add layers exclusively inside the active mask, inspect the **Heatmap** tab for layer density, and roll back or branch anytime via non-destructive **Pass History** checkpoints.

### Text Vinyl
Generate FH6 type-code JSON directly from typed Unicode text (**Latin**, **Japanese**, **Korean**, **Simplified/Traditional Chinese**):
- Browse discovered system fonts or upload `.ttf` / `.otf` / `.ttc` files.
- Enter exact `#RRGGBB` colors with the Forza HSB converter and shared color swatches.
- Import the resulting JSON on the **Import** tab using a plain white circle template, then save and reload in FH6.

---

## Important Rules & Runtime Files

- The FH6 template **must be ungrouped** before importing, and the layer count in the app must match the game exactly.
- Do not switch FH6 menus during auto-locate or import (initial template location can take up to 5 minutes).
- Transparent PNG regions are preserved and not imported as solid background shapes.
- **External folders created beside the EXE:**
  - `out/` — generated JSONs and checkpoints organized as `out/<image stem>/<ext>/`
  - `image/` — backups of source images grouped by extension
  - `runtime/` — logs, session state, UI preferences, and Region Paint workspaces
  - `webui-data/` — WebView2 local browser/UI cache
  - `config/settings/` — bundled and custom `.ini` presets

---

## Building from Source & Development

### Prerequisites
- **Windows 10/11** with an OpenCL-capable GPU driver (NVIDIA / AMD / Intel)
- **Rust toolchain** (`cargo` / `rustc`, Edition 2021) to build `engine/`
- **Python 3.10+** with a project `.venv` (for the Liquid Glass UI, tests, and PyInstaller packaging)

### Build & Test the Native Turbo Engine
```powershell
# Run Rust unit tests
cargo test --manifest-path engine\Cargo.toml

# Build optimized release binary and update bin/
cargo build --release --manifest-path engine\Cargo.toml
Copy-Item engine\target\release\forza-painter-turbo.exe bin\forza-painter-turbo.exe -Force
```

### Run Python Tests & Benchmarks
```powershell
# Run the full Python test suite (contract tests, previews, Region Paint, Text Vinyl, UI bridge)
.\.venv\Scripts\python.exe -m pytest -v

# Run Turbo vs Legacy quality & speed benchmarks
.\.venv\Scripts\python.exe tests\benchmarks\bench_generators.py
```

### Build the Standalone One-File EXE
```powershell
.\scripts\make_exe_release.ps1
```
Outputs `forza-painter-fh6-enhanced-v2.0.2.exe` and the release ZIP under `dist/`.

---

## Troubleshooting

- **FH6 import fails / process access denied:** close the app and run the `.exe` as **Administrator**.
- **GPU / OpenCL error or empty GPU list:** update your NVIDIA/AMD/Intel graphics drivers and click **Refresh GPUs**. *(Note: Intel OpenCL runtimes expose no device-pinning selector, so Intel GPUs can be listed but not forced.)*
- **Template cannot be located:** confirm FH6 is inside **Vinyl Group Editor**, the template is **ungrouped**, the layer count matches **exactly**, and you did not leave the editor menu while scanning.
- **Imported shapes look stale after full-shape/Text import:** save the vinyl group in FH6, exit, and reopen it to reload live game resources.
- **Need to report an issue:** use **Export detailed log** inside the app and attach it to an issue on [GitHub](https://github.com/alekz37/forza-painter-fh6-enhanced/issues).

---

## Resources, Credits & License

- **Upstream project:** [`bvzrays/forza-painter-fh6`](https://github.com/bvzrays/forza-painter-fh6)
- **Legacy GPU generator reference:** [`zjl88858/forza-painter-geometrize-gpu`](https://github.com/zjl88858/forza-painter-geometrize-gpu)
- **Preset Market:** [https://painter6.com](https://painter6.com)
- **Turbo Fork Comparison:** [docs/TURBO_FORK_COMPARISON.md](docs/TURBO_FORK_COMPARISON.md)
- **Full Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **Licenses:** [LICENSE](LICENSE) and [LICENSE.custom-importer](LICENSE.custom-importer) (Kloudy's FH6 Painter MIT attribution)
