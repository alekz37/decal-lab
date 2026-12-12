# Feature Specification: UI Studio Tools (`009-ui-studio-tools`)

## Overview
Add four user-requested desktop studio features to the Liquid Glass WebUI (`src/webui/`) and Python controller (`src/ui_bridge/`):
1. **OLED Pure-Black Theme** (`ui_theme: "glass" | "oled"`) with a low-footprint icon toggle in the bottom telemetry dock.
2. **Fullscreen Expandable Preview** inside `InGamePreviewModal` (`F` / `H` / `Esc`) and quick-expand triggers on every tab preview stage.
3. **Non-Destructive Image & JSON Crop Studio** (`src/crop_tools.py` + `crop_modal.js`) with explicit final FH6 layer count reporting (`after_layers`, `+4` boundary masks, `total_fh6_layers`, and `recommended_template`).
4. **Draw Studio Tab** (`src/ui_bridge/draw_mixin.py` + `tabs/draw.js`) with brush, eraser, geometric shapes, flood fill, eyedropper, symmetry, tracing reference overlay, undo/redo, and direct export to Generate JSON / Crop / Fullscreen Preview.

## Invariants
- Cropping never overwrites source images or JSON files.
- Cropped JSON files preserve FH6 coordinate conventions (`ROTATED_ELLIPSE` `(h, w)` semi-axes, rotation/skew bounds) and typecode boundary masks.
- Legacy and Turbo CLI/JSON contracts remain untouched.
