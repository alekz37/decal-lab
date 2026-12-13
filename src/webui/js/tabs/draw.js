import { callApi } from "../bridge.js";

const MAX_HISTORY = 40;
const HISTORY_MEMORY_BUDGET_BYTES = 160 * 1024 * 1024;
const QUICK_SWATCHES = [
  "#ffffff", "#000000", "#ff3b30", "#ff9500",
  "#ffcc00", "#30d158", "#0a84ff", "#af52de",
  "#8e8e93", "#c91c24", "#1457b8", "#00c7be",
];

export class DrawTab {
  constructor(app) {
    this.app = app;
    this.width = 1024;
    this.height = 1024;
    this.bgMode = "transparent"; // transparent | #000000 | #ffffff | custom
    this.bgCustomColor = "#1c1f26";

    this.tool = "brush"; // brush | eraser | line | rect | ellipse | fill | eyedropper
    this.color = "#ffffff";
    this.brushSize = 18;
    this.opacity = 1.0;
    this.shapeFilled = true;
    this.fillTolerance = 24;
    this.mirrorH = false;
    this.mirrorV = false;

    this.refImage = null;
    this.refOpacity = 0.35;

    this.zoom = 1.0;
    this.panX = 0;
    this.panY = 0;
    this._spaceHeld = false;
    this._panning = false;
    this._panStart = { x: 0, y: 0, panX: 0, panY: 0 };

    this._drawing = false;
    this._startPt = null;
    this._lastPt = null;
    this._midPt = null;
    this._shapePreview = null;

    this.history = [];
    this.historyIndex = -1;

    // Offscreen drawing layer (transparent RGBA)
    this.artCanvas = document.createElement("canvas");
    this.artCanvas.width = this.width;
    this.artCanvas.height = this.height;
    this.artCtx = this.artCanvas.getContext("2d", { willReadFrequently: true });

    // Stroke compositing buffers prevent overlapping alpha blotches on continuous drags
    this.strokeCanvas = document.createElement("canvas");
    this.strokeCanvas.width = this.width;
    this.strokeCanvas.height = this.height;
    this.strokeCtx = this.strokeCanvas.getContext("2d");

    this._preStrokeCanvas = document.createElement("canvas");
    this._preStrokeCanvas.width = this.width;
    this._preStrokeCanvas.height = this.height;
    this._preStrokeCtx = this._preStrokeCanvas.getContext("2d");
    this._useStrokeBuffer = false;

    this.els = {
      presetSeg: document.getElementById("draw-size-seg"),
      customSizeRow: document.getElementById("draw-custom-size-row"),
      widthInput: document.getElementById("draw-width-input"),
      heightInput: document.getElementById("draw-height-input"),
      applySizeBtn: document.getElementById("draw-apply-size-btn"),
      bgSeg: document.getElementById("draw-bg-seg"),
      bgCustomColor: document.getElementById("draw-bg-custom-color"),
      toolSeg: document.getElementById("draw-tool-seg"),
      sizeRange: document.getElementById("draw-brush-size"),
      sizeVal: document.getElementById("draw-brush-size-val"),
      opacityRange: document.getElementById("draw-opacity"),
      opacityVal: document.getElementById("draw-opacity-val"),
      shapeFillToggle: document.getElementById("draw-shape-fill"),
      toleranceRow: document.getElementById("draw-tolerance-row"),
      toleranceRange: document.getElementById("draw-tolerance"),
      toleranceVal: document.getElementById("draw-tolerance-val"),
      mirrorHToggle: document.getElementById("draw-mirror-h"),
      mirrorVToggle: document.getElementById("draw-mirror-v"),
      colorPicker: document.getElementById("draw-color-picker"),
      colorHex: document.getElementById("draw-color-hex"),
      swatches: document.getElementById("draw-swatches"),
      refPickBtn: document.getElementById("draw-ref-pick-btn"),
      refClearBtn: document.getElementById("draw-ref-clear-btn"),
      refOpacity: document.getElementById("draw-ref-opacity"),
      refOpacityVal: document.getElementById("draw-ref-opacity-val"),
      undoBtn: document.getElementById("draw-undo-btn"),
      redoBtn: document.getElementById("draw-redo-btn"),
      clearBtn: document.getElementById("draw-clear-btn"),
      zoomOutBtn: document.getElementById("draw-zoom-out"),
      zoomFitBtn: document.getElementById("draw-zoom-fit"),
      zoomInBtn: document.getElementById("draw-zoom-in"),
      dimsBadge: document.getElementById("draw-dims-badge"),
      coordsBadge: document.getElementById("draw-coords-badge"),
      viewport: document.getElementById("draw-viewport"),
      canvas: document.getElementById("draw-canvas"),
      expandBtn: document.getElementById("draw-expand-preview-btn"),
      cropBtn: document.getElementById("draw-crop-btn"),
      savePngBtn: document.getElementById("draw-save-png-btn"),
      sendGenBtn: document.getElementById("draw-send-generate-btn"),
    };

    this.ctx = this.els.canvas ? this.els.canvas.getContext("2d") : null;
    this._bindEvents();
    this._renderSwatches();
    this._pushHistory();
  }

  _bindEvents() {
    const { els } = this;
    if (!els.canvas) return;

    els.presetSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        els.presetSeg.querySelectorAll(".segmented-btn").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        const sizeVal = btn.dataset.size || "1024x1024";
        if (sizeVal === "custom") {
          els.customSizeRow.style.display = "flex";
          els.widthInput.value = String(this.width);
          els.heightInput.value = String(this.height);
        } else {
          els.customSizeRow.style.display = "none";
          const [w, h] = sizeVal.split("x").map((n) => parseInt(n, 10));
          if (w && h) this.resizeCanvas(w, h);
        }
      });
    });

    els.applySizeBtn.addEventListener("click", () => {
      const w = Math.max(64, Math.min(4096, parseInt(els.widthInput.value, 10) || 1024));
      const h = Math.max(64, Math.min(4096, parseInt(els.heightInput.value, 10) || 1024));
      els.widthInput.value = String(w);
      els.heightInput.value = String(h);
      this.resizeCanvas(w, h);
    });

    els.bgSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        els.bgSeg.querySelectorAll(".segmented-btn").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        this.bgMode = btn.dataset.bg || "transparent";
        this.render();
      });
    });
    els.bgCustomColor.addEventListener("input", () => {
      this.bgCustomColor = els.bgCustomColor.value;
      this.bgMode = "custom";
      els.bgSeg.querySelectorAll(".segmented-btn").forEach((b) => {
        b.classList.toggle("active", b.dataset.bg === "custom");
      });
      this.render();
    });

    els.toolSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => this.setTool(btn.dataset.tool || "brush"));
    });

    els.sizeRange.addEventListener("input", () => {
      this.brushSize = parseInt(els.sizeRange.value, 10) || 18;
      els.sizeVal.textContent = `${this.brushSize} px`;
    });
    els.opacityRange.addEventListener("input", () => {
      const pct = parseInt(els.opacityRange.value, 10) || 100;
      this.opacity = Math.max(0.05, Math.min(1, pct / 100));
      els.opacityVal.textContent = `${pct}%`;
    });
    els.shapeFillToggle.addEventListener("change", () => {
      this.shapeFilled = els.shapeFillToggle.checked;
    });
    els.toleranceRange.addEventListener("input", () => {
      this.fillTolerance = parseInt(els.toleranceRange.value, 10) || 24;
      els.toleranceVal.textContent = String(this.fillTolerance);
    });
    els.mirrorHToggle.addEventListener("change", () => {
      this.mirrorH = els.mirrorHToggle.checked;
      this.render();
    });
    els.mirrorVToggle.addEventListener("change", () => {
      this.mirrorV = els.mirrorVToggle.checked;
      this.render();
    });

    els.colorPicker.addEventListener("input", () => this.setColor(els.colorPicker.value));
    els.colorHex.addEventListener("change", () => {
      const val = els.colorHex.value.trim();
      if (/^#[0-9a-fA-F]{6}$/.test(val)) {
        this.setColor(val);
      } else {
        els.colorHex.value = this.color;
      }
    });

    els.refPickBtn.addEventListener("click", async () => {
      const res = await callApi("pick_draw_reference_image");
      if (res && res.ok && res.data_url) {
        const img = new Image();
        img.onload = () => {
          this.refImage = img;
          els.refClearBtn.disabled = false;
          this.render();
        };
        img.src = res.data_url;
      }
    });
    els.refClearBtn.addEventListener("click", () => {
      this.refImage = null;
      els.refClearBtn.disabled = true;
      this.render();
    });
    els.refOpacity.addEventListener("input", () => {
      const pct = parseInt(els.refOpacity.value, 10) || 35;
      this.refOpacity = pct / 100;
      els.refOpacityVal.textContent = `${pct}%`;
      this.render();
    });

    els.undoBtn.addEventListener("click", () => this.undo());
    els.redoBtn.addEventListener("click", () => this.redo());
    els.clearBtn.addEventListener("click", () => this.clearCanvas());

    els.zoomOutBtn.addEventListener("click", () => this.zoomBy(1 / 1.25));
    els.zoomInBtn.addEventListener("click", () => this.zoomBy(1.25));
    els.zoomFitBtn.addEventListener("click", () => this.fitToView());

    els.savePngBtn.addEventListener("click", () => this.exportPng({ askPath: true, addToGenerate: false }));
    els.sendGenBtn.addEventListener("click", () => this.sendToGenerate());
    if (els.cropBtn) {
      els.cropBtn.addEventListener("click", () => this.cropCurrentDrawing());
    }
    if (els.expandBtn) {
      els.expandBtn.addEventListener("click", () => this.previewFullscreen());
    }

    els.canvas.addEventListener("wheel", (e) => this._onWheel(e), { passive: false });
    els.canvas.addEventListener("pointerdown", (e) => this._onPointerDown(e));
    els.canvas.addEventListener("pointermove", (e) => this._onPointerMove(e));
    els.canvas.addEventListener("pointerup", (e) => this._onPointerUp(e));
    els.canvas.addEventListener("pointercancel", (e) => this._onPointerUp(e));

    window.addEventListener("keydown", (e) => this._onKeyDown(e));
    window.addEventListener("keyup", (e) => {
      if (e.code === "Space") this._spaceHeld = false;
    });

    if (typeof ResizeObserver !== "undefined") {
      this._resizeObserver = new ResizeObserver(() => {
        if (this.app.activeTab === "draw") {
          this._syncCanvasSize();
          this.render();
        }
      });
      this._resizeObserver.observe(els.viewport);
    }
  }

  onTabActivated() {
    requestAnimationFrame(() => {
      this._syncCanvasSize();
      this.fitToView();
    });
  }

  setTool(tool) {
    this.tool = tool;
    this.els.toolSeg.querySelectorAll(".segmented-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.tool === tool);
    });
    if (this.els.toleranceRow) {
      this.els.toleranceRow.style.display = tool === "fill" ? "flex" : "none";
    }
    this.els.canvas.style.cursor = tool === "eyedropper" ? "copy" : "crosshair";
  }

  setColor(hex) {
    this.color = hex.toLowerCase();
    this.els.colorPicker.value = this.color;
    this.els.colorHex.value = this.color;
  }

  _renderSwatches() {
    const wrap = this.els.swatches;
    if (!wrap) return;
    wrap.innerHTML = "";
    for (const hex of QUICK_SWATCHES) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "txt-swatch-btn";
      btn.style.background = hex;
      btn.title = hex;
      btn.addEventListener("click", () => this.setColor(hex));
      wrap.appendChild(btn);
    }
  }

  resizeCanvas(newW, newH) {
    if (newW === this.width && newH === this.height) return;
    const prev = document.createElement("canvas");
    prev.width = this.width;
    prev.height = this.height;
    prev.getContext("2d").drawImage(this.artCanvas, 0, 0);

    this.width = newW;
    this.height = newH;
    this.artCanvas.width = newW;
    this.artCanvas.height = newH;
    this.artCtx.clearRect(0, 0, newW, newH);
    this.artCtx.drawImage(prev, 0, 0);

    this.strokeCanvas.width = newW;
    this.strokeCanvas.height = newH;
    this._preStrokeCanvas.width = newW;
    this._preStrokeCanvas.height = newH;
    this._useStrokeBuffer = false;

    this.history = [];
    this.historyIndex = -1;
    this._pushHistory();
    this.els.dimsBadge.textContent = `${this.width}×${this.height}`;
    this.fitToView();
  }

  clearCanvas() {
    this.artCtx.clearRect(0, 0, this.width, this.height);
    this._pushHistory();
    this.render();
  }

  _maxHistory() {
    const bytesPerSnap = Math.max(1, this.width * this.height * 4);
    return Math.max(
      4,
      Math.min(MAX_HISTORY, Math.floor(HISTORY_MEMORY_BUDGET_BYTES / bytesPerSnap))
    );
  }

  _pushHistory() {
    const snap = this.artCtx.getImageData(0, 0, this.width, this.height);
    if (this.historyIndex < this.history.length - 1) {
      this.history = this.history.slice(0, this.historyIndex + 1);
    }
    this.history.push(snap);
    const maxHistory = this._maxHistory();
    while (this.history.length > maxHistory) {
      this.history.shift();
    }
    this.historyIndex = this.history.length - 1;
    this._updateHistoryButtons();
  }

  _updateHistoryButtons() {
    if (this.els.undoBtn) this.els.undoBtn.disabled = this.historyIndex <= 0;
    if (this.els.redoBtn) this.els.redoBtn.disabled = this.historyIndex >= this.history.length - 1;
  }

  undo() {
    if (this.historyIndex <= 0) return;
    this.historyIndex--;
    this.artCtx.putImageData(this.history[this.historyIndex], 0, 0);
    this._updateHistoryButtons();
    this.render();
  }

  redo() {
    if (this.historyIndex >= this.history.length - 1) return;
    this.historyIndex++;
    this.artCtx.putImageData(this.history[this.historyIndex], 0, 0);
    this._updateHistoryButtons();
    this.render();
  }

  _syncCanvasSize() {
    const { viewport, canvas } = this.els;
    const rect = viewport.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
  }

  fitToView() {
    const rect = this.els.viewport.getBoundingClientRect();
    const vpW = Math.max(1, rect.width);
    const vpH = Math.max(1, rect.height);
    const pad = 32;
    const scale = Math.min((vpW - pad * 2) / this.width, (vpH - pad * 2) / this.height);
    this.zoom = Math.max(0.05, Math.min(8.0, scale));
    this.panX = (vpW - this.width * this.zoom) / 2;
    this.panY = (vpH - this.height * this.zoom) / 2;
    this.els.dimsBadge.textContent = `${this.width}×${this.height}`;
    this.render();
  }

  zoomBy(factor) {
    const rect = this.els.viewport.getBoundingClientRect();
    this._zoomAt(this.zoom * factor, rect.width / 2, rect.height / 2);
  }

  _zoomAt(nextZoom, vx, vy) {
    const clamped = Math.max(0.05, Math.min(16.0, nextZoom));
    const wx = (vx - this.panX) / this.zoom;
    const wy = (vy - this.panY) / this.zoom;
    this.zoom = clamped;
    this.panX = vx - wx * this.zoom;
    this.panY = vy - wy * this.zoom;
    this.render();
  }

  _onWheel(e) {
    e.preventDefault();
    const rect = this.els.viewport.getBoundingClientRect();
    const vx = e.clientX - rect.left;
    const vy = e.clientY - rect.top;
    this._zoomAt(this.zoom * (e.deltaY < 0 ? 1.15 : 1 / 1.15), vx, vy);
  }

  _toArtCoords(clientX, clientY) {
    const rect = this.els.canvas.getBoundingClientRect();
    const vx = clientX - rect.left;
    const vy = clientY - rect.top;
    return {
      vx,
      vy,
      x: (vx - this.panX) / this.zoom,
      y: (vy - this.panY) / this.zoom,
    };
  }

  _mirrorPoints(x, y) {
    const pts = [[x, y]];
    if (this.mirrorH) pts.push([this.width - x, y]);
    if (this.mirrorV) pts.push([x, this.height - y]);
    if (this.mirrorH && this.mirrorV) pts.push([this.width - x, this.height - y]);
    return pts;
  }

  _compositeBufferedStroke() {
    const art = this.artCtx;
    art.save();
    art.clearRect(0, 0, this.width, this.height);
    art.globalCompositeOperation = "source-over";
    art.globalAlpha = 1.0;
    art.drawImage(this._preStrokeCanvas, 0, 0);
    art.globalCompositeOperation =
      this.tool === "eraser" ? "destination-out" : "source-over";
    art.globalAlpha = this.opacity;
    art.drawImage(this.strokeCanvas, 0, 0);
    art.restore();
  }

  _strokeSegment(p0, p1, p2) {
    const buffered = this._useStrokeBuffer;
    const ctx = buffered ? this.strokeCtx : this.artCtx;
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.lineWidth = this.brushSize;
    if (buffered) {
      ctx.globalCompositeOperation = "source-over";
      ctx.strokeStyle =
        this.tool === "eraser" ? "rgba(0,0,0,1)" : this._rgbaString(this.color, 1.0);
    } else if (this.tool === "eraser") {
      ctx.globalCompositeOperation = "destination-out";
      ctx.strokeStyle = `rgba(0,0,0,${this.opacity})`;
    } else {
      ctx.globalCompositeOperation = "source-over";
      ctx.strokeStyle = this._rgbaString(this.color, this.opacity);
    }

    const p0s = this._mirrorPoints(p0.x, p0.y);
    const p1s = this._mirrorPoints(p1.x, p1.y);
    const p2s = this._mirrorPoints(p2.x, p2.y);
    for (let i = 0; i < p0s.length; i++) {
      ctx.beginPath();
      ctx.moveTo(p0s[i][0], p0s[i][1]);
      ctx.quadraticCurveTo(p1s[i][0], p1s[i][1], p2s[i][0], p2s[i][1]);
      ctx.stroke();
    }
    ctx.restore();
    if (buffered) this._compositeBufferedStroke();
  }

  _stampDot(pt) {
    const buffered = this._useStrokeBuffer;
    const ctx = buffered ? this.strokeCtx : this.artCtx;
    ctx.save();
    if (buffered) {
      ctx.globalCompositeOperation = "source-over";
      ctx.fillStyle =
        this.tool === "eraser" ? "rgba(0,0,0,1)" : this._rgbaString(this.color, 1.0);
    } else if (this.tool === "eraser") {
      ctx.globalCompositeOperation = "destination-out";
      ctx.fillStyle = `rgba(0,0,0,${this.opacity})`;
    } else {
      ctx.globalCompositeOperation = "source-over";
      ctx.fillStyle = this._rgbaString(this.color, this.opacity);
    }
    for (const [mx, my] of this._mirrorPoints(pt.x, pt.y)) {
      ctx.beginPath();
      ctx.arc(mx, my, this.brushSize / 2, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
    if (buffered) this._compositeBufferedStroke();
  }

  _rgbaString(hex, alpha) {
    const r = parseInt(hex.slice(1, 3), 16) || 0;
    const g = parseInt(hex.slice(3, 5), 16) || 0;
    const b = parseInt(hex.slice(5, 7), 16) || 0;
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  _drawShapeToCtx(ctx, tool, p0, p1) {
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.lineWidth = this.brushSize;
    const rgba = this._rgbaString(this.color, this.opacity);
    ctx.strokeStyle = rgba;
    ctx.fillStyle = rgba;

    const starts = this._mirrorPoints(p0.x, p0.y);
    const ends = this._mirrorPoints(p1.x, p1.y);
    for (let i = 0; i < starts.length; i++) {
      const [sx, sy] = starts[i];
      const [ex, ey] = ends[i];
      if (tool === "line") {
        ctx.beginPath();
        ctx.moveTo(sx, sy);
        ctx.lineTo(ex, ey);
        ctx.stroke();
      } else if (tool === "rect") {
        const rx = Math.min(sx, ex);
        const ry = Math.min(sy, ey);
        const rw = Math.abs(ex - sx);
        const rh = Math.abs(ey - sy);
        if (this.shapeFilled) ctx.fillRect(rx, ry, rw, rh);
        else ctx.strokeRect(rx, ry, rw, rh);
      } else if (tool === "ellipse") {
        const cx = (sx + ex) / 2;
        const cy = (sy + ey) / 2;
        const rx = Math.max(0.5, Math.abs(ex - sx) / 2);
        const ry = Math.max(0.5, Math.abs(ey - sy) / 2);
        ctx.beginPath();
        ctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
        if (this.shapeFilled) ctx.fill();
        else ctx.stroke();
      }
    }
    ctx.restore();
  }

  _floodFill(startX, startY) {
    const x0 = Math.floor(startX);
    const y0 = Math.floor(startY);
    if (x0 < 0 || y0 < 0 || x0 >= this.width || y0 >= this.height) return;

    const seenSeeds = new Set();
    const seeds = [];
    for (const [mx, my] of this._mirrorPoints(startX, startY)) {
      const fx = Math.floor(mx);
      const fy = Math.floor(my);
      if (fx < 0 || fy < 0 || fx >= this.width || fy >= this.height) continue;
      const key = `${fx},${fy}`;
      if (!seenSeeds.has(key)) {
        seenSeeds.add(key);
        seeds.push([fx, fy]);
      }
    }
    if (seeds.length === 0) return;

    const imgData = this.artCtx.getImageData(0, 0, this.width, this.height);
    const data = imgData.data;

    const tr = parseInt(this.color.slice(1, 3), 16) || 0;
    const tg = parseInt(this.color.slice(3, 5), 16) || 0;
    const tb = parseInt(this.color.slice(5, 7), 16) || 0;
    const ta = Math.round(this.opacity * 255);

    const tol = this.fillTolerance;
    const visited = new Uint8Array(this.width * this.height);
    let changed = false;

    for (const [sx, sy] of seeds) {
      const seedPix = sy * this.width + sx;
      if (visited[seedPix]) continue;
      const idx0 = seedPix * 4;
      const sr = data[idx0];
      const sg = data[idx0 + 1];
      const sb = data[idx0 + 2];
      const sa = data[idx0 + 3];
      if (sr === tr && sg === tg && sb === tb && sa === ta) continue;

      changed = true;
      const stack = [sx, sy];
      const matches = (pIdx) => {
        const i = pIdx * 4;
        return (
          Math.abs(data[i] - sr) <= tol &&
          Math.abs(data[i + 1] - sg) <= tol &&
          Math.abs(data[i + 2] - sb) <= tol &&
          Math.abs(data[i + 3] - sa) <= tol
        );
      };

      while (stack.length > 0) {
        const y = stack.pop();
        const x = stack.pop();
        let lx = x;
        while (lx >= 0 && !visited[y * this.width + lx] && matches(y * this.width + lx)) {
          lx--;
        }
        lx++;
        let rx = x;
        while (rx < this.width && !visited[y * this.width + rx] && matches(y * this.width + rx)) {
          rx++;
        }
        rx--;

        let spanAbove = false;
        let spanBelow = false;
        for (let cx = lx; cx <= rx; cx++) {
          const p = y * this.width + cx;
          visited[p] = 1;
          const i = p * 4;
          data[i] = tr;
          data[i + 1] = tg;
          data[i + 2] = tb;
          data[i + 3] = ta;

          if (y > 0) {
            const up = (y - 1) * this.width + cx;
            const upMatch = !visited[up] && matches(up);
            if (!spanAbove && upMatch) {
              stack.push(cx, y - 1);
              spanAbove = true;
            } else if (spanAbove && !upMatch) {
              spanAbove = false;
            }
          }
          if (y < this.height - 1) {
            const dn = (y + 1) * this.width + cx;
            const dnMatch = !visited[dn] && matches(dn);
            if (!spanBelow && dnMatch) {
              stack.push(cx, y + 1);
              spanBelow = true;
            } else if (spanBelow && !dnMatch) {
              spanBelow = false;
            }
          }
        }
      }
    }

    if (!changed) return;
    this.artCtx.putImageData(imgData, 0, 0);
    this._pushHistory();
    this.render();
  }

  _pickColorAt(x, y) {
    const px = Math.floor(x);
    const py = Math.floor(y);
    if (px < 0 || py < 0 || px >= this.width || py >= this.height) return;
    const pixel = this.artCtx.getImageData(px, py, 1, 1).data;
    let r = pixel[0];
    let g = pixel[1];
    let b = pixel[2];
    if (pixel[3] === 0 && this.bgMode !== "transparent") {
      const bgHex = this.bgMode === "custom" ? this.bgCustomColor : this.bgMode;
      r = parseInt(bgHex.slice(1, 3), 16) || 0;
      g = parseInt(bgHex.slice(3, 5), 16) || 0;
      b = parseInt(bgHex.slice(5, 7), 16) || 0;
    }
    const hex = `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
    this.setColor(hex);
  }

  _constrainShapeEnd(p0, p1, shiftKey) {
    if (!shiftKey) return p1;
    const dx = p1.x - p0.x;
    const dy = p1.y - p0.y;
    if (this.tool === "line") {
      const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
      const dist = Math.hypot(dx, dy);
      return { x: p0.x + Math.cos(angle) * dist, y: p0.y + Math.sin(angle) * dist };
    }
    const size = Math.max(Math.abs(dx), Math.abs(dy));
    return {
      x: p0.x + Math.sign(dx || 1) * size,
      y: p0.y + Math.sign(dy || 1) * size,
    };
  }

  _onPointerDown(e) {
    const pt = this._toArtCoords(e.clientX, e.clientY);
    if (e.button === 1 || (e.button === 0 && this._spaceHeld)) {
      this._panning = true;
      this._panStart = { x: e.clientX, y: e.clientY, panX: this.panX, panY: this.panY };
      this.els.canvas.style.cursor = "grabbing";
      return;
    }
    if (e.button !== 0) return;

    if (e.altKey || this.tool === "eyedropper") {
      this._pickColorAt(pt.x, pt.y);
      return;
    }

    if (this.tool === "fill") {
      this._floodFill(pt.x, pt.y);
      return;
    }

    this._drawing = true;
    this._startPt = pt;
    this._lastPt = pt;
    this._midPt = pt;

    if (this.tool === "brush" || this.tool === "eraser") {
      this._useStrokeBuffer = this.opacity < 1.0;
      if (this._useStrokeBuffer) {
        this._preStrokeCtx.clearRect(0, 0, this.width, this.height);
        this._preStrokeCtx.drawImage(this.artCanvas, 0, 0);
        this.strokeCtx.clearRect(0, 0, this.width, this.height);
      }
      this._stampDot(pt);
      this.render();
    } else {
      this._useStrokeBuffer = false;
      this._shapePreview = { p0: pt, p1: pt };
    }

    try {
      this.els.canvas.setPointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }
  }

  _onPointerMove(e) {
    const pt = this._toArtCoords(e.clientX, e.clientY);
    const ix = Math.floor(pt.x);
    const iy = Math.floor(pt.y);
    if (this.els.coordsBadge) {
      this.els.coordsBadge.textContent =
        ix >= 0 && iy >= 0 && ix < this.width && iy < this.height
          ? `X: ${ix} , Y: ${iy}`
          : "X: — , Y: —";
    }

    if (this._panning) {
      this.panX = this._panStart.panX + (e.clientX - this._panStart.x);
      this.panY = this._panStart.panY + (e.clientY - this._panStart.y);
      this.render();
      return;
    }
    if (!this._drawing) return;

    if (this.tool === "brush" || this.tool === "eraser") {
      const mid = { x: (this._lastPt.x + pt.x) / 2, y: (this._lastPt.y + pt.y) / 2 };
      this._strokeSegment(this._midPt, this._lastPt, mid);
      this._midPt = mid;
      this._lastPt = pt;
      this.render();
    } else {
      const endPt = this._constrainShapeEnd(this._startPt, pt, e.shiftKey);
      this._shapePreview = { p0: this._startPt, p1: endPt };
      this.render();
    }
  }

  _onPointerUp(e) {
    if (this._panning) {
      this._panning = false;
      this.els.canvas.style.cursor = this.tool === "eyedropper" ? "copy" : "crosshair";
      return;
    }
    if (!this._drawing) return;
    this._drawing = false;

    if (this.tool === "brush" || this.tool === "eraser") {
      this._strokeSegment(this._midPt, this._lastPt, this._lastPt);
      if (this._useStrokeBuffer) {
        this._useStrokeBuffer = false;
        this.strokeCtx.clearRect(0, 0, this.width, this.height);
      }
    } else if (this._shapePreview) {
      this._drawShapeToCtx(this.artCtx, this.tool, this._shapePreview.p0, this._shapePreview.p1);
      this._shapePreview = null;
    }

    this._pushHistory();
    this.render();
    try {
      this.els.canvas.releasePointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }
  }

  _onKeyDown(e) {
    if (this.app.activeTab !== "draw") return;
    if (
      (this.app.cropModal && this.app.cropModal.isOpen) ||
      (this.app.ingamePreview && this.app.ingamePreview.isOpen) ||
      (this.app.subjectModal && this.app.subjectModal.isOpen)
    ) {
      return;
    }
    const tag = (e.target && e.target.tagName) || "";
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

    if (e.code === "Space") {
      e.preventDefault();
      this._spaceHeld = true;
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      if (e.shiftKey) this.redo();
      else this.undo();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
      e.preventDefault();
      this.redo();
    }
  }

  render() {
    if (!this.ctx) return;
    this._syncCanvasSize();
    const rect = this.els.viewport.getBoundingClientRect();
    const vpW = Math.max(1, rect.width);
    const vpH = Math.max(1, rect.height);
    const dpr = window.devicePixelRatio || 1;
    const ctx = this.ctx;

    ctx.save();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, vpW, vpH);

    const dx = this.panX;
    const dy = this.panY;
    const dw = this.width * this.zoom;
    const dh = this.height * this.zoom;

    // Background of artboard
    ctx.save();
    ctx.beginPath();
    ctx.rect(dx, dy, dw, dh);
    ctx.clip();

    if (this.bgMode === "transparent") {
      ctx.fillStyle = "#1c1e24";
      ctx.fillRect(dx, dy, dw, dh);
      const tile = 16;
      ctx.fillStyle = "#262a33";
      for (let y = Math.floor(dy / tile) * tile; y < dy + dh; y += tile) {
        for (let x = Math.floor(dx / tile) * tile; x < dx + dw; x += tile) {
          if (((Math.floor(x / tile) + Math.floor(y / tile)) & 1) === 0) {
            ctx.fillRect(x, y, tile, tile);
          }
        }
      }
    } else {
      ctx.fillStyle = this.bgMode === "custom" ? this.bgCustomColor : this.bgMode;
      ctx.fillRect(dx, dy, dw, dh);
    }

    if (this.refImage) {
      ctx.save();
      ctx.globalAlpha = this.refOpacity;
      const scale = Math.min(dw / this.refImage.naturalWidth, dh / this.refImage.naturalHeight);
      const rw = this.refImage.naturalWidth * scale;
      const rh = this.refImage.naturalHeight * scale;
      ctx.drawImage(this.refImage, dx + (dw - rw) / 2, dy + (dh - rh) / 2, rw, rh);
      ctx.restore();
    }

    ctx.imageSmoothingEnabled = this.zoom < 3.0;
    ctx.drawImage(this.artCanvas, dx, dy, dw, dh);

    if (this._shapePreview) {
      ctx.save();
      ctx.translate(dx, dy);
      ctx.scale(this.zoom, this.zoom);
      this._drawShapeToCtx(ctx, this.tool, this._shapePreview.p0, this._shapePreview.p1);
      ctx.restore();
    }

    // Symmetry guides
    if (this.mirrorH || this.mirrorV) {
      ctx.strokeStyle = "rgba(10, 132, 255, 0.45)";
      ctx.lineWidth = 1;
      ctx.setLineDash([5, 5]);
      ctx.beginPath();
      if (this.mirrorH) {
        ctx.moveTo(dx + dw / 2, dy);
        ctx.lineTo(dx + dw / 2, dy + dh);
      }
      if (this.mirrorV) {
        ctx.moveTo(dx, dy + dh / 2);
        ctx.lineTo(dx + dw, dy + dh / 2);
      }
      ctx.stroke();
      ctx.setLineDash([]);
    }

    ctx.restore();

    // Artboard border
    ctx.strokeStyle = "rgba(255, 255, 255, 0.28)";
    ctx.lineWidth = 1;
    ctx.strokeRect(Math.round(dx) + 0.5, Math.round(dy) + 0.5, Math.round(dw), Math.round(dh));
    ctx.restore();
  }

  _composeExportDataUrl() {
    const out = document.createElement("canvas");
    out.width = this.width;
    out.height = this.height;
    const octx = out.getContext("2d");
    if (this.bgMode !== "transparent") {
      octx.fillStyle = this.bgMode === "custom" ? this.bgCustomColor : this.bgMode;
      octx.fillRect(0, 0, this.width, this.height);
    }
    octx.drawImage(this.artCanvas, 0, 0);
    return out.toDataURL("image/png");
  }

  async exportPng({ askPath = false, addToGenerate = false } = {}) {
    const dataUrl = this._composeExportDataUrl();
    return callApi("save_drawing_png", dataUrl, "", addToGenerate, askPath);
  }

  async sendToGenerate() {
    const res = await this.exportPng({ askPath: false, addToGenerate: true });
    if (res && res.ok && res.path) {
      this.app.switchTab("generate");
      if (this.app.generateTab) {
        this.app.generateTab.selectImage(res.path);
      }
    }
  }

  async cropCurrentDrawing() {
    const res = await this.exportPng({ askPath: false, addToGenerate: false });
    if (res && res.ok && res.path && this.app.cropModal) {
      this.app.cropModal.open("image", res.path);
    }
  }

  async previewFullscreen() {
    const res = await this.exportPng({ askPath: false, addToGenerate: false });
    if (res && res.ok && res.path && this.app.ingamePreview) {
      this.app.ingamePreview.open("image", res.path, { forceImage: true, fullscreen: true });
    }
  }
}
