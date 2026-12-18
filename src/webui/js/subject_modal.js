import { callApi } from "./bridge.js";

function loadImageElement(src) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = (err) => reject(err);
    img.src = src;
  });
}

export class SubjectModal {
  constructor(app) {
    this.app = app;
    this.isOpen = false;
    this.imagePath = null;
    this.onSaved = null;
    this.tool = "brush_add"; // brush_add | brush_sub | rect_add | rect_sub | ellipse_add | ellipse_sub
    this.brushSize = 32;
    this.featherPx = 4;
    this.overlayOpacity = 0.55;

    this._loadToken = 0;
    this._width = 0;
    this._height = 0;
    this._imgCanvas = document.createElement("canvas");
    this._imgCtx = this._imgCanvas.getContext("2d", { willReadFrequently: true });
    this._maskCanvas = document.createElement("canvas");
    this._maskCtx = this._maskCanvas.getContext("2d", { willReadFrequently: true });
    this._compCanvas = document.createElement("canvas");
    this._compCtx = this._compCanvas.getContext("2d");

    this._undoStack = [];
    this._redoStack = [];
    this._drawing = false;
    this._dragStart = null;
    this._dragCurrent = null;
    this._hoverPt = null;
    this._lastPt = null;

    this.els = {
      modal: document.getElementById("subject-modal"),
      filename: document.getElementById("subj-filename"),
      coverageBadge: document.getElementById("subj-coverage-badge"),
      closeBtn: document.getElementById("subj-close-btn"),
      cancelBtn: document.getElementById("subj-cancel-btn"),
      saveBtn: document.getElementById("subj-save-btn"),
      toolSeg: document.getElementById("subj-tool-seg"),
      brushSize: document.getElementById("subj-brush-size"),
      brushVal: document.getElementById("subj-brush-val"),
      feather: document.getElementById("subj-feather"),
      featherVal: document.getElementById("subj-feather-val"),
      opacity: document.getElementById("subj-opacity"),
      opacityVal: document.getElementById("subj-opacity-val"),
      undoBtn: document.getElementById("subj-undo-btn"),
      redoBtn: document.getElementById("subj-redo-btn"),
      invertBtn: document.getElementById("subj-invert-btn"),
      redetectBtn: document.getElementById("subj-redetect-btn"),
      resetBtn: document.getElementById("subj-reset-btn"),
      viewport: document.getElementById("subj-viewport"),
      canvas: document.getElementById("subj-canvas"),
      loading: document.getElementById("subj-loading"),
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

    els.toolSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        els.toolSeg.querySelectorAll(".segmented-btn").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        this.tool = btn.dataset.tool || "brush_add";
        this.render();
      });
    });

    els.brushSize.addEventListener("input", () => {
      this.brushSize = parseInt(els.brushSize.value, 10) || 32;
      els.brushVal.textContent = `${this.brushSize} px`;
      this.render();
    });
    els.feather.addEventListener("input", () => {
      this.featherPx = parseInt(els.feather.value, 10) || 0;
      els.featherVal.textContent = `${this.featherPx} px`;
    });
    els.opacity.addEventListener("input", () => {
      this.overlayOpacity = Math.max(0.1, Math.min(0.95, (parseInt(els.opacity.value, 10) || 55) / 100));
      els.opacityVal.textContent = `${Math.round(this.overlayOpacity * 100)}%`;
      this._recompositeMask();
      this.render();
    });

    els.undoBtn.addEventListener("click", () => this.undo());
    els.redoBtn.addEventListener("click", () => this.redo());
    els.invertBtn.addEventListener("click", () => this.invertMask());
    els.redetectBtn.addEventListener("click", () => this.redetectMask());
    els.resetBtn.addEventListener("click", () => this.resetMask());
    els.saveBtn.addEventListener("click", () => this.save());

    els.canvas.addEventListener("pointerdown", (e) => this._onPointerDown(e));
    els.canvas.addEventListener("pointermove", (e) => this._onPointerMove(e));
    els.canvas.addEventListener("pointerup", (e) => this._onPointerUp(e));
    els.canvas.addEventListener("pointercancel", (e) => this._onPointerUp(e));
    els.canvas.addEventListener("pointerleave", () => {
      this._hoverPt = null;
      if (!this._drawing) this.render();
    });

    window.addEventListener("keydown", (e) => {
      if (!this.isOpen) return;
      if (e.key === "Escape") {
        e.preventDefault();
        this.close();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) this.redo();
        else this.undo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        this.redo();
      } else if (e.key === "[" || e.key === "]") {
        const delta = e.key === "[" ? -4 : 4;
        const next = Math.max(4, Math.min(120, this.brushSize + delta));
        this.brushSize = next;
        els.brushSize.value = String(next);
        els.brushVal.textContent = `${next} px`;
        this.render();
      }
    });
  }

  async open(imagePath, initialMaskInfo = null, onSaved = null) {
    if (!this.els.modal || !imagePath) return;
    this.imagePath = imagePath;
    this.onSaved = onSaved;
    this.isOpen = true;
    this._drawing = false;
    this._dragStart = null;
    this._dragCurrent = null;
    this._undoStack = [];
    this._redoStack = [];
    this._syncHistoryButtons();

    const base = String(imagePath).split(/[\\/]/).pop() || "";
    this.els.filename.textContent = base;
    this.els.filename.style.display = base ? "inline-flex" : "none";
    this.els.coverageBadge.style.display = "none";
    this.els.loading.style.display = "flex";
    this.els.saveBtn.disabled = true;
    this.els.modal.classList.add("open");

    const token = ++this._loadToken;
    try {
      const [prevRes, maskRes] = await Promise.all([
        callApi("get_preview", "image", imagePath, false),
        initialMaskInfo && initialMaskInfo.mask_data_url
          ? Promise.resolve(initialMaskInfo)
          : callApi("detect_subject_mask", imagePath, false),
      ]);
      if (token !== this._loadToken || !this.isOpen) return;
      if (!prevRes || !prevRes.ok || !prevRes.data_url) {
        this.els.loading.style.display = "none";
        return;
      }

      const srcImg = await loadImageElement(prevRes.data_url);
      if (token !== this._loadToken || !this.isOpen) return;

      this._width = srcImg.naturalWidth || srcImg.width || 512;
      this._height = srcImg.naturalHeight || srcImg.height || 512;
      this._imgCanvas.width = this._width;
      this._imgCanvas.height = this._height;
      this._imgCtx.clearRect(0, 0, this._width, this._height);
      this._imgCtx.drawImage(srcImg, 0, 0, this._width, this._height);

      this._maskCanvas.width = this._width;
      this._maskCanvas.height = this._height;
      this._compCanvas.width = this._width;
      this._compCanvas.height = this._height;
      this.els.canvas.width = this._width;
      this.els.canvas.height = this._height;

      if (maskRes && maskRes.ok && maskRes.mask_data_url) {
        await this._loadMaskFromDataUrl(maskRes.mask_data_url);
      } else {
        this._maskCtx.fillStyle = "#ffffff";
        this._maskCtx.fillRect(0, 0, this._width, this._height);
      }
      if (token !== this._loadToken || !this.isOpen) return;

      this._pushHistory();
      this._updateCoverageBadge();
      this._recompositeMask();
      this.els.saveBtn.disabled = false;
      this.render();
    } finally {
      if (token === this._loadToken) {
        this.els.loading.style.display = "none";
      }
    }
  }

  close() {
    if (!this.els.modal) return;
    this._loadToken += 1;
    this.isOpen = false;
    this._drawing = false;
    this.els.modal.classList.remove("open");
  }

  async _loadMaskFromDataUrl(dataUrl) {
    const maskImg = await loadImageElement(dataUrl);
    this._maskCtx.clearRect(0, 0, this._width, this._height);
    this._maskCtx.drawImage(maskImg, 0, 0, this._width, this._height);
  }

  _pushHistory() {
    if (!this._width || !this._height) return;
    const snap = this._maskCtx.getImageData(0, 0, this._width, this._height);
    this._undoStack.push(snap);
    if (this._undoStack.length > 20) this._undoStack.shift();
    this._redoStack = [];
    this._syncHistoryButtons();
  }

  _syncHistoryButtons() {
    if (this.els.undoBtn) this.els.undoBtn.disabled = this._undoStack.length <= 1;
    if (this.els.redoBtn) this.els.redoBtn.disabled = this._redoStack.length === 0;
  }

  undo() {
    if (this._undoStack.length <= 1) return;
    const cur = this._undoStack.pop();
    this._redoStack.push(cur);
    const prev = this._undoStack[this._undoStack.length - 1];
    this._maskCtx.putImageData(prev, 0, 0);
    this._syncHistoryButtons();
    this._updateCoverageBadge();
    this._recompositeMask();
    this.render();
  }

  redo() {
    if (!this._redoStack.length) return;
    const next = this._redoStack.pop();
    this._undoStack.push(next);
    this._maskCtx.putImageData(next, 0, 0);
    this._syncHistoryButtons();
    this._updateCoverageBadge();
    this._recompositeMask();
    this.render();
  }

  invertMask() {
    if (!this._width || !this._height) return;
    const imgData = this._maskCtx.getImageData(0, 0, this._width, this._height);
    const d = imgData.data;
    for (let i = 0; i < d.length; i += 4) {
      const inv = 255 - d[i];
      d[i] = inv;
      d[i + 1] = inv;
      d[i + 2] = inv;
      d[i + 3] = 255;
    }
    this._maskCtx.putImageData(imgData, 0, 0);
    this._pushHistory();
    this._updateCoverageBadge();
    this._recompositeMask();
    this.render();
  }

  async redetectMask() {
    if (!this.imagePath) return;
    const token = ++this._loadToken;
    this.els.loading.style.display = "flex";
    try {
      const res = await callApi("detect_subject_mask", this.imagePath, true);
      if (token !== this._loadToken || !this.isOpen) return;
      if (res && res.ok && res.mask_data_url) {
        await this._loadMaskFromDataUrl(res.mask_data_url);
        this._pushHistory();
        this._updateCoverageBadge();
        this._recompositeMask();
        this.render();
      }
    } finally {
      if (token === this._loadToken) this.els.loading.style.display = "none";
    }
  }

  async resetMask() {
    if (!this.imagePath) return;
    const token = ++this._loadToken;
    this.els.loading.style.display = "flex";
    try {
      const res = await callApi("reset_subject_mask", this.imagePath);
      if (token !== this._loadToken || !this.isOpen) return;
      if (res && res.ok && res.mask_data_url) {
        await this._loadMaskFromDataUrl(res.mask_data_url);
        this._pushHistory();
        this._updateCoverageBadge();
        this._recompositeMask();
        this.render();
      }
    } finally {
      if (token === this._loadToken) this.els.loading.style.display = "none";
    }
  }

  async save() {
    if (!this.imagePath || !this._width || !this._height) return;
    this.els.saveBtn.disabled = true;
    this.els.loading.style.display = "flex";
    try {
      const dataUrl = this._maskCanvas.toDataURL("image/png");
      const res = await callApi("save_subject_mask_edits", this.imagePath, dataUrl, this.featherPx);
      if (res && res.ok) {
        if (typeof this.onSaved === "function") {
          this.onSaved(res);
        }
        this.close();
      }
    } finally {
      this.els.saveBtn.disabled = false;
      this.els.loading.style.display = "none";
    }
  }

  _updateCoverageBadge() {
    if (!this.els.coverageBadge || !this._width || !this._height) return;
    const d = this._maskCtx.getImageData(0, 0, this._width, this._height).data;
    let fg = 0;
    const total = this._width * this._height;
    for (let i = 0; i < d.length; i += 4) {
      if (d[i] >= 128) fg += 1;
    }
    const pct = total > 0 ? Math.round((fg / total) * 100) : 0;
    this.els.coverageBadge.textContent = `${pct}%`;
    this.els.coverageBadge.style.display = "inline-flex";
  }

  _canvasPoint(e) {
    const rect = this.els.canvas.getBoundingClientRect();
    const sx = rect.width > 0 ? this._width / rect.width : 1;
    const sy = rect.height > 0 ? this._height / rect.height : 1;
    return {
      x: Math.max(0, Math.min(this._width, (e.clientX - rect.left) * sx)),
      y: Math.max(0, Math.min(this._height, (e.clientY - rect.top) * sy)),
    };
  }

  _brushRadiusInImage() {
    const rect = this.els.canvas.getBoundingClientRect();
    const scale = rect.width > 0 ? this._width / rect.width : 1;
    return Math.max(2, (this.brushSize * 0.5) * scale);
  }

  _isAddTool() {
    return this.tool.endsWith("_add");
  }

  _onPointerDown(e) {
    if (e.button !== 0 || !this._width || !this._height) return;
    const pt = this._canvasPoint(e);
    this._hoverPt = pt;
    this._drawing = true;
    this._lastPt = pt;
    this._dragStart = pt;
    this._dragCurrent = pt;
    try {
      this.els.canvas.setPointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }

    if (this.tool === "brush_add" || this.tool === "brush_sub") {
      this._paintBrushSegment(pt, pt);
      this._recompositeMask();
    }
    this.render();
  }

  _onPointerMove(e) {
    if (!this._width || !this._height) return;
    const pt = this._canvasPoint(e);
    this._hoverPt = pt;
    if (!this._drawing) {
      this.render();
      return;
    }
    if (this.tool === "brush_add" || this.tool === "brush_sub") {
      this._paintBrushSegment(this._lastPt || pt, pt);
      this._lastPt = pt;
      this._recompositeMask();
    } else {
      this._dragCurrent = pt;
    }
    this.render();
  }

  _onPointerUp(e) {
    if (!this._drawing) return;
    this._drawing = false;
    try {
      this.els.canvas.releasePointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }

    if (this._dragStart && this._dragCurrent && !(this.tool === "brush_add" || this.tool === "brush_sub")) {
      const x0 = Math.min(this._dragStart.x, this._dragCurrent.x);
      const y0 = Math.min(this._dragStart.y, this._dragCurrent.y);
      const w = Math.abs(this._dragCurrent.x - this._dragStart.x);
      const h = Math.abs(this._dragCurrent.y - this._dragStart.y);
      if (w >= 2 && h >= 2) {
        this._maskCtx.save();
        this._maskCtx.fillStyle = this._isAddTool() ? "#ffffff" : "#000000";
        if (this.tool.startsWith("rect_")) {
          this._maskCtx.fillRect(x0, y0, w, h);
        } else if (this.tool.startsWith("ellipse_")) {
          this._maskCtx.beginPath();
          this._maskCtx.ellipse(x0 + w * 0.5, y0 + h * 0.5, w * 0.5, h * 0.5, 0, 0, Math.PI * 2);
          this._maskCtx.fill();
        }
        this._maskCtx.restore();
      }
    }

    this._dragStart = null;
    this._dragCurrent = null;
    this._lastPt = null;
    this._pushHistory();
    this._updateCoverageBadge();
    this._recompositeMask();
    this.render();
  }

  _paintBrushSegment(p0, p1) {
    const r = this._brushRadiusInImage();
    this._maskCtx.save();
    this._maskCtx.strokeStyle = this._isAddTool() ? "#ffffff" : "#000000";
    this._maskCtx.fillStyle = this._isAddTool() ? "#ffffff" : "#000000";
    this._maskCtx.lineWidth = r * 2;
    this._maskCtx.lineCap = "round";
    this._maskCtx.lineJoin = "round";
    this._maskCtx.beginPath();
    this._maskCtx.moveTo(p0.x, p0.y);
    this._maskCtx.lineTo(p1.x, p1.y);
    this._maskCtx.stroke();
    this._maskCtx.beginPath();
    this._maskCtx.arc(p1.x, p1.y, r, 0, Math.PI * 2);
    this._maskCtx.fill();
    this._maskCtx.restore();
  }

  _recompositeMask() {
    if (!this._width || !this._height) return;
    const w = this._width;
    const h = this._height;

    const srcData = this._imgCtx.getImageData(0, 0, w, h);
    const mData = this._maskCtx.getImageData(0, 0, w, h);
    const outData = this._compCtx.createImageData(w, h);
    const s = srcData.data;
    const m = mData.data;
    const o = outData.data;
    const dimStrength = this.overlayOpacity;

    for (let i = 0; i < s.length; i += 4) {
      const mv = m[i] / 255.0;
      const bgFactor = 1.0 - dimStrength * (1.0 - mv);
      // Cool slate tint on dimmed background, clean highlight on subject
      o[i] = Math.round(s[i] * bgFactor + 14 * dimStrength * (1.0 - mv));
      o[i + 1] = Math.round(s[i + 1] * bgFactor + 20 * dimStrength * (1.0 - mv));
      o[i + 2] = Math.round(s[i + 2] * bgFactor + 38 * dimStrength * (1.0 - mv));
      o[i + 3] = s[i + 3];
    }
    this._compCtx.putImageData(outData, 0, 0);
  }

  render() {
    if (!this.ctx || !this._width || !this._height) return;
    const w = this._width;
    const h = this._height;

    this.ctx.clearRect(0, 0, w, h);
    this.ctx.drawImage(this._compCanvas, 0, 0);

    if (this._drawing && this._dragStart && this._dragCurrent && !(this.tool === "brush_add" || this.tool === "brush_sub")) {
      const x0 = Math.min(this._dragStart.x, this._dragCurrent.x);
      const y0 = Math.min(this._dragStart.y, this._dragCurrent.y);
      const rw = Math.abs(this._dragCurrent.x - this._dragStart.x);
      const rh = Math.abs(this._dragCurrent.y - this._dragStart.y);
      this.ctx.save();
      this.ctx.strokeStyle = this._isAddTool() ? "#4ade80" : "#f87171";
      this.ctx.lineWidth = 2;
      this.ctx.setLineDash([6, 4]);
      if (this.tool.startsWith("rect_")) {
        this.ctx.strokeRect(x0, y0, rw, rh);
      } else {
        this.ctx.beginPath();
        this.ctx.ellipse(x0 + rw * 0.5, y0 + rh * 0.5, rw * 0.5, rh * 0.5, 0, 0, Math.PI * 2);
        this.ctx.stroke();
      }
      this.ctx.restore();
    }

    if (this._hoverPt && (this.tool === "brush_add" || this.tool === "brush_sub")) {
      const r = this._brushRadiusInImage();
      this.ctx.save();
      this.ctx.strokeStyle = this._isAddTool() ? "#4ade80" : "#f87171";
      this.ctx.lineWidth = Math.max(1.5, w * 0.0025);
      this.ctx.beginPath();
      this.ctx.arc(this._hoverPt.x, this._hoverPt.y, r, 0, Math.PI * 2);
      this.ctx.stroke();
      this.ctx.restore();
    }
  }
}
