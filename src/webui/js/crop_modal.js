import { callApi } from "./bridge.js";

const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const STANDARD_TEMPLATES = [100, 500, 1000, 1500, 2000, 3000];

function recommendTemplate(totalLayers) {
  if (totalLayers > 3000) return null;
  for (const t of STANDARD_TEMPLATES) {
    if (t >= totalLayers) return t;
  }
  return 3000;
}

export class CropModal {
  constructor(app) {
    this.app = app;
    this.isOpen = false;
    this.kind = "image";
    this.sourcePath = null;
    this.data = null;
    this.rasterImage = null;
    this.offscreenCanvas = null;
    this.onComplete = null;
    this.lastJsonResult = null;

    this.aspectRatio = 0; // 0 = free
    this.crop = { x: 0, y: 0, w: 100, h: 100 };
    this.view = { scale: 1, offsetX: 0, offsetY: 0 };

    this._dragMode = null; // null | "move" | "new" | handle
    this._dragStart = { px: 0, py: 0, crop: null };
    this._loadToken = 0;

    this.els = {
      modal: document.getElementById("crop-modal"),
      title: document.getElementById("crop-modal-title"),
      filename: document.getElementById("crop-filename"),
      dimsBadge: document.getElementById("crop-dims-badge"),
      closeBtn: document.getElementById("crop-close-btn"),
      viewport: document.getElementById("crop-viewport"),
      canvas: document.getElementById("crop-canvas"),
      loading: document.getElementById("crop-loading"),
      ratioSeg: document.getElementById("crop-ratio-seg"),
      xInput: document.getElementById("crop-x-input"),
      yInput: document.getElementById("crop-y-input"),
      wInput: document.getElementById("crop-w-input"),
      hInput: document.getElementById("crop-h-input"),
      resetBtn: document.getElementById("crop-reset-btn"),
      jsonOptions: document.getElementById("crop-json-options"),
      jsonModeSelect: document.getElementById("crop-json-mode"),
      jsonEstimate: document.getElementById("crop-json-estimate"),
      imageOptions: document.getElementById("crop-image-options"),
      replaceQueueToggle: document.getElementById("crop-replace-queue"),
      resultBanner: document.getElementById("crop-result-banner"),
      resultTitle: document.getElementById("crop-result-title"),
      resultDetails: document.getElementById("crop-result-details"),
      goImportBtn: document.getElementById("crop-go-import-btn"),
      cancelBtn: document.getElementById("crop-cancel-btn"),
      applyBtn: document.getElementById("crop-apply-btn"),
    };

    this.ctx = this.els.canvas ? this.els.canvas.getContext("2d") : null;
    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;
    if (!els.modal) return;

    els.closeBtn.addEventListener("click", () => this.close());
    els.cancelBtn.addEventListener("click", () => this.close());
    els.modal.addEventListener("click", (e) => {
      if (e.target === els.modal) this.close();
    });

    els.ratioSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        els.ratioSeg.querySelectorAll(".segmented-btn").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        const val = btn.dataset.ratio || "0";
        this.aspectRatio = Number(val) || 0;
        if (this.aspectRatio > 0 && this.data) {
          this._enforceAspectRatio();
          this._syncInputs();
          this.render();
        }
      });
    });

    for (const inp of [els.xInput, els.yInput, els.wInput, els.hInput]) {
      inp.addEventListener("change", () => this._onInputsChanged());
    }

    els.resetBtn.addEventListener("click", () => this.resetCrop());
    if (els.jsonModeSelect) {
      els.jsonModeSelect.addEventListener("change", () => this._updateJsonEstimate());
    }
    els.applyBtn.addEventListener("click", () => this.applyCrop());

    if (els.goImportBtn) {
      els.goImportBtn.addEventListener("click", () => {
        const outPath = this.lastJsonResult && this.lastJsonResult.output_path;
        const tmpl = this.lastJsonResult && this.lastJsonResult.recommended_template;
        this.close();
        if (outPath) {
          this.app.switchTab("import");
          if (this.app.importTab) {
            this.app.importTab.selectJson(outPath);
            if (tmpl && this.app.importTab.els.layerCountInput && !this.app.importTab.els.layerCountInput.value.trim()) {
              this.app.importTab.els.layerCountInput.value = String(tmpl);
            }
          }
        }
      });
    }

    els.canvas.addEventListener("pointerdown", (e) => this._onPointerDown(e));
    els.canvas.addEventListener("pointermove", (e) => this._onPointerMove(e));
    els.canvas.addEventListener("pointerup", (e) => this._onPointerUp(e));
    els.canvas.addEventListener("pointercancel", (e) => this._onPointerUp(e));

    window.addEventListener("keydown", (e) => {
      if (!this.isOpen) return;
      if (e.key === "Escape") {
        e.preventDefault();
        this.close();
      }
    });

    if (typeof ResizeObserver !== "undefined") {
      this._resizeObserver = new ResizeObserver(() => {
        if (this.isOpen) {
          this._syncCanvasSize();
          this.render();
        }
      });
      this._resizeObserver.observe(els.viewport);
    }
  }

  async open(kind, path, options = {}) {
    if (!path) return;
    const token = ++this._loadToken;
    this.kind = kind === "json" ? "json" : "image";
    this.sourcePath = path;
    this.onComplete = options.onComplete || null;
    this.lastJsonResult = null;
    this.isOpen = true;

    const { els } = this;
    els.modal.classList.add("open");
    els.loading.style.display = "block";
    els.resultBanner.style.display = "none";
    els.applyBtn.disabled = true;
    els.jsonOptions.style.display = this.kind === "json" ? "flex" : "none";
    els.imageOptions.style.display = this.kind === "image" ? "flex" : "none";
    els.title.textContent = this.app.tr(this.kind === "json" ? "crop_json_title" : "crop_image_title");

    this._syncCanvasSize();
    const res = await callApi("get_ingame_preview_data", this.kind, path);
    if (token !== this._loadToken || !this.isOpen) return;

    if (!res || !res.ok) {
      els.loading.style.display = "none";
      els.filename.textContent = (res && res.error) || this.app.tr("preview_unavailable");
      els.filename.style.display = "inline-flex";
      this.data = null;
      this.render();
      return;
    }

    this.data = res;
    this.rasterImage = null;
    this.offscreenCanvas = null;

    els.filename.textContent = res.name || "";
    els.filename.style.display = res.name ? "inline-flex" : "none";

    if (res.mode === "vector") {
      this._buildVectorOffscreen();
      els.loading.style.display = "none";
      els.applyBtn.disabled = false;
      this.resetCrop();
      return;
    }

    const img = new Image();
    img.onload = () => {
      if (token !== this._loadToken || !this.isOpen) return;
      this.rasterImage = img;
      if (!this.data.width || !this.data.height) {
        this.data.width = img.naturalWidth || 1;
        this.data.height = img.naturalHeight || 1;
      }
      els.loading.style.display = "none";
      els.applyBtn.disabled = false;
      this.resetCrop();
    };
    img.onerror = () => {
      if (token !== this._loadToken || !this.isOpen) return;
      els.loading.style.display = "none";
      this.render();
    };
    img.src = res.data_url;
  }

  close() {
    this.isOpen = false;
    this._dragMode = null;
    this.els.modal.classList.remove("open");
  }

  _buildVectorOffscreen() {
    if (!this.data || this.data.mode !== "vector") return;
    const w = Math.max(1, this.data.width);
    const h = Math.max(1, this.data.height);
    const scale = Math.max(w, h) > 1600 ? 1600 / Math.max(w, h) : 1.0;
    const c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(w * scale));
    c.height = Math.max(1, Math.round(h * scale));
    const octx = c.getContext("2d");
    octx.scale(scale, scale);
    if (this.app.ingamePreview) {
      const prevData = this.app.ingamePreview.data;
      this.app.ingamePreview.data = this.data;
      this.app.ingamePreview._drawShapes(octx, this.data.layer_count || 0, null);
      this.app.ingamePreview.data = prevData;
    }
    this.offscreenCanvas = c;
  }

  resetCrop() {
    if (!this.data) return;
    const w = Math.max(1, this.data.width);
    const h = Math.max(1, this.data.height);
    const padX = Math.round(w * 0.08);
    const padY = Math.round(h * 0.08);
    this.crop = {
      x: padX,
      y: padY,
      w: Math.max(1, w - padX * 2),
      h: Math.max(1, h - padY * 2),
    };
    if (this.aspectRatio > 0) this._enforceAspectRatio();
    this._syncInputs();
    this._updateJsonEstimate();
    this.render();
  }

  _enforceAspectRatio() {
    if (!this.data || this.aspectRatio <= 0) return;
    const maxW = this.data.width;
    const maxH = this.data.height;
    let w = this.crop.w;
    let h = Math.max(1, Math.round(w / this.aspectRatio));
    if (this.crop.y + h > maxH) {
      h = Math.max(1, maxH - this.crop.y);
      w = Math.max(1, Math.round(h * this.aspectRatio));
    }
    if (this.crop.x + w > maxW) {
      w = Math.max(1, maxW - this.crop.x);
      h = Math.max(1, Math.round(w / this.aspectRatio));
    }
    this.crop.w = Math.max(1, w);
    this.crop.h = Math.max(1, h);
  }

  _clampCrop() {
    if (!this.data) return;
    const maxW = Math.max(1, this.data.width);
    const maxH = Math.max(1, this.data.height);
    this.crop.x = Math.max(0, Math.min(maxW - 1, Math.round(this.crop.x)));
    this.crop.y = Math.max(0, Math.min(maxH - 1, Math.round(this.crop.y)));
    this.crop.w = Math.max(1, Math.min(maxW - this.crop.x, Math.round(this.crop.w)));
    this.crop.h = Math.max(1, Math.min(maxH - this.crop.y, Math.round(this.crop.h)));
  }

  _syncInputs() {
    const { els, crop, data } = this;
    els.xInput.value = String(crop.x);
    els.yInput.value = String(crop.y);
    els.wInput.value = String(crop.w);
    els.hInput.value = String(crop.h);
    if (data) {
      els.dimsBadge.textContent = `${crop.w}×${crop.h} / ${data.width}×${data.height}`;
      els.dimsBadge.style.display = "inline-flex";
    }
  }

  _onInputsChanged() {
    if (!this.data) return;
    const { els } = this;
    this.crop.x = parseInt(els.xInput.value, 10) || 0;
    this.crop.y = parseInt(els.yInput.value, 10) || 0;
    this.crop.w = parseInt(els.wInput.value, 10) || 1;
    this.crop.h = parseInt(els.hInput.value, 10) || 1;
    this._clampCrop();
    if (this.aspectRatio > 0) this._enforceAspectRatio();
    this._syncInputs();
    this._updateJsonEstimate();
    this.render();
  }

  _estimateVectorLayers() {
    if (!this.data || this.data.mode !== "vector" || !Array.isArray(this.data.shapes)) {
      return null;
    }
    const mode = this.els.jsonModeSelect ? this.els.jsonModeSelect.value : "mask_edge";
    const minCx = this.crop.x;
    const minCy = this.crop.y;
    const maxCx = this.crop.x + this.crop.w;
    const maxCy = this.crop.y + this.crop.h;

    let count = 0;
    for (const s of this.data.shapes) {
      const type = s[0];
      const x = s[5];
      const y = s[6];
      const w = Math.abs(s[7]);
      const h = Math.abs(s[8]);
      let hx = w * 0.5;
      let hy = h * 0.5;
      if (type === 16) {
        const rot = ((s[9] || 0) - 90) * Math.PI / 180;
        hx = Math.hypot(h * Math.cos(rot), w * Math.sin(rot));
        hy = Math.hypot(h * Math.sin(rot), w * Math.cos(rot));
      } else if (type !== 1) {
        const skew = s.length >= 11 ? Math.abs(Number(s[10]) || 0) : 0;
        const b = 0.5 * Math.hypot(w + skew * h, h);
        hx = b;
        hy = b;
      }
      const sMinX = x - hx;
      const sMaxX = x + hx;
      const sMinY = y - hy;
      const sMaxY = y + hy;

      if (mode === "inside_only") {
        if (sMinX >= minCx && sMaxX <= maxCx && sMinY >= minCy && sMaxY <= maxCy) count++;
      } else {
        if (sMaxX >= minCx && sMinX <= maxCx && sMaxY >= minCy && sMinY <= maxCy) count++;
      }
    }
    return count;
  }

  _updateJsonEstimate() {
    if (this.kind !== "json" || !this.els.jsonEstimate || !this.data) return;
    const totalOrig = this.data.layer_count || 0;
    const est = this._estimateVectorLayers();
    if (est === null) {
      this.els.jsonEstimate.textContent = `${totalOrig} layers (total calculated on save)`;
      return;
    }
    const hasBg = Array.isArray(this.data.background) && this.data.background.length >= 4 && this.data.background[3] > 0;
    const bgLayers = hasBg ? 1 : 0;
    const withMasks = est + bgLayers + 4;
    const tmpl = recommendTemplate(withMasks);
    const tmplText = tmpl ? `${tmpl} template` : ">3000 (over limit)";
    const bgNote = bgLayers ? " +1 bg" : "";
    this.els.jsonEstimate.textContent = `~${est} / ${totalOrig} drawable (${bgNote} +4 masks = ${withMasks} total • ${tmplText})`;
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

  _computeView() {
    const rect = this.els.viewport.getBoundingClientRect();
    const vpW = Math.max(1, rect.width);
    const vpH = Math.max(1, rect.height);
    if (!this.data || !this.data.width || !this.data.height) {
      this.view = { scale: 1, offsetX: 0, offsetY: 0, vpW, vpH };
      return this.view;
    }
    const pad = 28;
    const scale = Math.min((vpW - pad * 2) / this.data.width, (vpH - pad * 2) / this.data.height);
    const safeScale = Math.max(0.02, scale);
    const dispW = this.data.width * safeScale;
    const dispH = this.data.height * safeScale;
    this.view = {
      scale: safeScale,
      offsetX: (vpW - dispW) / 2,
      offsetY: (vpH - dispH) / 2,
      vpW,
      vpH,
    };
    return this.view;
  }

  _toWorld(clientX, clientY) {
    const rect = this.els.canvas.getBoundingClientRect();
    const vx = clientX - rect.left;
    const vy = clientY - rect.top;
    return {
      vx,
      vy,
      wx: (vx - this.view.offsetX) / this.view.scale,
      wy: (vy - this.view.offsetY) / this.view.scale,
    };
  }

  _hitHandle(vx, vy) {
    const { scale, offsetX, offsetY } = this.view;
    const x1 = offsetX + this.crop.x * scale;
    const y1 = offsetY + this.crop.y * scale;
    const x2 = x1 + this.crop.w * scale;
    const y2 = y1 + this.crop.h * scale;
    const mx = (x1 + x2) / 2;
    const my = (y1 + y2) / 2;

    const pts = {
      nw: [x1, y1],
      n: [mx, y1],
      ne: [x2, y1],
      e: [x2, my],
      se: [x2, y2],
      s: [mx, y2],
      sw: [x1, y2],
      w: [x1, my],
    };
    const r = 10;
    for (const h of HANDLES) {
      const [hx, hy] = pts[h];
      if (Math.abs(vx - hx) <= r && Math.abs(vy - hy) <= r) {
        return h;
      }
    }
    if (vx >= x1 && vx <= x2 && vy >= y1 && vy <= y2) {
      return "move";
    }
    return "new";
  }

  _cursorForHit(hit) {
    const map = {
      nw: "nwse-resize",
      se: "nwse-resize",
      ne: "nesw-resize",
      sw: "nesw-resize",
      n: "ns-resize",
      s: "ns-resize",
      e: "ew-resize",
      w: "ew-resize",
      move: "move",
      new: "crosshair",
    };
    return map[hit] || "crosshair";
  }

  _onPointerDown(e) {
    if (e.button !== 0 || !this.data) return;
    const pt = this._toWorld(e.clientX, e.clientY);
    const hit = this._hitHandle(pt.vx, pt.vy);
    this._dragMode = hit;
    this._dragStart = {
      wx: pt.wx,
      wy: pt.wy,
      crop: { ...this.crop },
    };
    try {
      this.els.canvas.setPointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }
  }

  _onPointerMove(e) {
    if (!this.data) return;
    const pt = this._toWorld(e.clientX, e.clientY);
    if (!this._dragMode) {
      const hit = this._hitHandle(pt.vx, pt.vy);
      this.els.canvas.style.cursor = this._cursorForHit(hit);
      return;
    }

    const dx = pt.wx - this._dragStart.wx;
    const dy = pt.wy - this._dragStart.wy;
    const orig = this._dragStart.crop;
    const maxW = this.data.width;
    const maxH = this.data.height;

    if (this._dragMode === "move") {
      this.crop.x = Math.max(0, Math.min(maxW - orig.w, Math.round(orig.x + dx)));
      this.crop.y = Math.max(0, Math.min(maxH - orig.h, Math.round(orig.y + dy)));
    } else if (this._dragMode === "new") {
      const sx = Math.max(0, Math.min(maxW, this._dragStart.wx));
      const sy = Math.max(0, Math.min(maxH, this._dragStart.wy));
      const ex = Math.max(0, Math.min(maxW, pt.wx));
      const ey = Math.max(0, Math.min(maxH, pt.wy));
      let w = Math.max(4, Math.abs(ex - sx));
      let h = this.aspectRatio > 0 ? Math.max(4, w / this.aspectRatio) : Math.max(4, Math.abs(ey - sy));
      let x = ex >= sx ? sx : sx - w;
      let y = ey >= sy ? sy : sy - h;
      if (x < 0) {
        w += x;
        x = 0;
        if (this.aspectRatio > 0) h = Math.max(1, w / this.aspectRatio);
      }
      if (y < 0) {
        h += y;
        y = 0;
        if (this.aspectRatio > 0) w = Math.max(1, h * this.aspectRatio);
      }
      this.crop = { x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(h) };
      this._clampCrop();
      if (this.aspectRatio > 0) this._enforceAspectRatio();
    } else {
      let x1 = orig.x;
      let y1 = orig.y;
      let x2 = orig.x + orig.w;
      let y2 = orig.y + orig.h;
      const m = this._dragMode;
      if (m.includes("w")) x1 = Math.min(x2 - 4, Math.max(0, orig.x + dx));
      if (m.includes("e")) x2 = Math.max(x1 + 4, Math.min(maxW, x2 + dx));
      if (m.includes("n")) y1 = Math.min(y2 - 4, Math.max(0, orig.y + dy));
      if (m.includes("s")) y2 = Math.max(y1 + 4, Math.min(maxH, y2 + dy));

      let w = x2 - x1;
      let h = y2 - y1;
      if (this.aspectRatio > 0) {
        if (m === "n" || m === "s") {
          w = h * this.aspectRatio;
          if (x1 + w > maxW) {
            w = maxW - x1;
            h = w / this.aspectRatio;
          }
          if (m === "n") y1 = y2 - h;
        } else {
          h = w / this.aspectRatio;
          if (m.includes("n")) {
            y1 = y2 - h;
            if (y1 < 0) {
              y1 = 0;
              h = y2;
              w = h * this.aspectRatio;
              if (m.includes("w")) x1 = x2 - w;
            }
          } else if (y1 + h > maxH) {
            h = maxH - y1;
            w = h * this.aspectRatio;
            if (m.includes("w")) x1 = x2 - w;
          }
        }
      }
      this.crop = { x: Math.round(x1), y: Math.round(y1), w: Math.round(w), h: Math.round(h) };
      this._clampCrop();
      if (this.aspectRatio > 0) this._enforceAspectRatio();
    }

    this._syncInputs();
    this._updateJsonEstimate();
    this.render();
  }

  _onPointerUp(e) {
    if (!this._dragMode) return;
    this._dragMode = null;
    try {
      this.els.canvas.releasePointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }
  }

  render() {
    if (!this.ctx || !this.isOpen) return;
    this._syncCanvasSize();
    const dpr = window.devicePixelRatio || 1;
    const view = this._computeView();
    const ctx = this.ctx;

    ctx.save();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, view.vpW, view.vpH);

    const imgSource = this.data && (this.offscreenCanvas || this.rasterImage);
    if (!this.data || !imgSource) {
      ctx.restore();
      return;
    }

    const dispW = this.data.width * view.scale;
    const dispH = this.data.height * view.scale;
    ctx.drawImage(imgSource, view.offsetX, view.offsetY, dispW, dispH);

    // Darken outside crop box
    const cx = view.offsetX + this.crop.x * view.scale;
    const cy = view.offsetY + this.crop.y * view.scale;
    const cw = this.crop.w * view.scale;
    const ch = this.crop.h * view.scale;

    ctx.fillStyle = "rgba(0, 0, 0, 0.58)";
    ctx.beginPath();
    ctx.rect(view.offsetX, view.offsetY, dispW, dispH);
    ctx.rect(cx, cy, cw, ch);
    ctx.fill("evenodd");

    // Rule of thirds
    ctx.strokeStyle = "rgba(255, 255, 255, 0.25)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 1; i <= 2; i++) {
      const gx = cx + (cw * i) / 3;
      const gy = cy + (ch * i) / 3;
      ctx.moveTo(gx, cy);
      ctx.lineTo(gx, cy + ch);
      ctx.moveTo(cx, gy);
      ctx.lineTo(cx + cw, gy);
    }
    ctx.stroke();

    // Crop border
    ctx.strokeStyle = "#0a84ff";
    ctx.lineWidth = 2;
    ctx.strokeRect(cx, cy, cw, ch);

    // Handles
    const mx = cx + cw / 2;
    const my = cy + ch / 2;
    const handlePts = [
      [cx, cy], [mx, cy], [cx + cw, cy],
      [cx + cw, my], [cx + cw, cy + ch],
      [mx, cy + ch], [cx, cy + ch], [cx, my],
    ];
    ctx.fillStyle = "#ffffff";
    ctx.strokeStyle = "#0a84ff";
    ctx.lineWidth = 1.5;
    for (const [hx, hy] of handlePts) {
      ctx.fillRect(hx - 4, hy - 4, 8, 8);
      ctx.strokeRect(hx - 4, hy - 4, 8, 8);
    }

    ctx.restore();
  }

  _showCropError(message) {
    const { els } = this;
    els.resultTitle.textContent = "Crop failed";
    els.resultDetails.textContent = message || "Unable to save cropped file.";
    if (els.goImportBtn) els.goImportBtn.style.display = "none";
    els.resultBanner.style.display = "flex";
  }

  async applyCrop() {
    if (!this.sourcePath || !this.data) return;
    this.els.applyBtn.disabled = true;
    this.els.resultBanner.style.display = "none";
    try {
      if (this.kind === "image") {
        const replace = Boolean(this.els.replaceQueueToggle && this.els.replaceQueueToggle.checked);
        const res = await callApi(
          "crop_image",
          this.sourcePath,
          this.crop.x,
          this.crop.y,
          this.crop.w,
          this.crop.h,
          replace,
        );
        this.els.applyBtn.disabled = false;
        if (res && res.ok) {
          if (this.onComplete) this.onComplete(res);
          this.close();
        } else {
          this._showCropError((res && res.error) || "Crop failed");
        }
        return;
      }

      const mode = this.els.jsonModeSelect ? this.els.jsonModeSelect.value : "mask_edge";
      const res = await callApi(
        "crop_json",
        this.sourcePath,
        this.crop.x,
        this.crop.y,
        this.crop.w,
        this.crop.h,
        mode,
        true,
      );
      this.els.applyBtn.disabled = false;
      if (res && res.ok) {
        this.lastJsonResult = res;
        this._showJsonCropResult(res);
        if (this.onComplete) this.onComplete(res);
      } else {
        this._showCropError((res && res.error) || "Crop failed");
      }
    } catch (err) {
      console.error("Crop error:", err);
      this.els.applyBtn.disabled = false;
      this._showCropError(String(err));
    }
  }

  _showJsonCropResult(res) {
    const { els } = this;
    const tmpl = res.recommended_template;
    const tmplLabel = tmpl
      ? `${tmpl} layers`
      : `> 3000 layers (exceeds single FH6 vinyl group limit!)`;
    const bgNote = res.background_layers ? ` + ${res.background_layers} bg` : "";
    if (els.goImportBtn) els.goImportBtn.style.display = "inline-flex";
    els.resultTitle.textContent = `Cropped JSON saved: ${res.name} (${res.width}×${res.height})`;
    els.resultDetails.textContent =
      `Final drawable layers: ${res.after_layers} (was ${res.before_layers}, removed ${res.removed_layers})  •  ` +
      `Total FH6 layers (${bgNote ? `${bgNote.trim()}, ` : ""}+${res.boundary_mask_layers} boundary masks): ${res.total_fh6_layers}  •  ` +
      `Recommended in-game template: ${tmplLabel}`;
    els.resultBanner.style.display = "flex";
  }
}
