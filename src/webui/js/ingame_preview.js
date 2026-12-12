import { callApi } from "./bridge.js";

const MIN_ZOOM = 0.1;
const MAX_ZOOM = 16.0;
const OFFSCREEN_MAX_DIM = 2048;

export class InGamePreviewModal {
  constructor(app) {
    this.app = app;
    this.isOpen = false;
    this.data = null;
    this.linkedSourcePath = null;
    this.linkedJsonPath = null;

    this.zoom = 1.0;
    this.fitZoom = 1.0;
    this.panX = 0;
    this.panY = 0;

    this.surface = "studio";
    this.customColor = "#2463eb";
    this.showGrid = true;
    this.showGloss = true;
    this.isFullscreen = false;
    this.hudHidden = false;
    this.visibleLayers = 0;

    this.isDragging = false;
    this.dragStartX = 0;
    this.dragStartY = 0;
    this.dragOriginPanX = 0;
    this.dragOriginPanY = 0;

    this.offscreenCanvas = null;
    this.offscreenScale = 1.0;
    this.rasterImage = null;
    this.crispTimer = null;
    this.isSettledHighZoom = false;
    this.sliderRaf = null;
    this.loadToken = 0;

    this.els = {
      modal: document.getElementById("ingame-preview-modal"),
      modalDialog: document.querySelector("#ingame-preview-modal .ingame-modal"),
      filename: document.getElementById("igp-filename"),
      meta: document.getElementById("igp-meta"),
      switchBtn: document.getElementById("igp-switch-source-btn"),
      cropBtn: document.getElementById("igp-crop-btn"),
      openFileBtn: document.getElementById("igp-open-file-btn"),
      hudToggleBtn: document.getElementById("igp-hud-toggle-btn"),
      fullscreenBtn: document.getElementById("igp-fullscreen-btn"),
      closeBtn: document.getElementById("igp-close-btn"),
      swatchesWrap: document.getElementById("igp-surface-swatches"),
      swatches: Array.from(document.querySelectorAll("#igp-surface-swatches .igp-swatch")),
      customColor: document.getElementById("igp-custom-color"),
      gridToggle: document.getElementById("igp-grid-toggle"),
      glossToggle: document.getElementById("igp-gloss-toggle"),
      zoomOutBtn: document.getElementById("igp-zoom-out"),
      zoomReadoutBtn: document.getElementById("igp-zoom-readout"),
      zoomInBtn: document.getElementById("igp-zoom-in"),
      zoomFitBtn: document.getElementById("igp-zoom-fit"),
      viewport: document.getElementById("igp-viewport"),
      canvas: document.getElementById("igp-canvas"),
      glossOverlay: document.getElementById("igp-gloss-overlay"),
      loading: document.getElementById("igp-loading"),
      coords: document.getElementById("igp-coords"),
      layerBar: document.getElementById("igp-layer-bar"),
      layerSlider: document.getElementById("igp-layer-slider"),
      layerReadout: document.getElementById("igp-layer-readout"),
    };

    this.ctx = this.els.canvas ? this.els.canvas.getContext("2d") : null;
    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;
    if (!els.modal) return;

    els.closeBtn.addEventListener("click", () => this.close());
    els.modal.addEventListener("click", (e) => {
      if (e.target === els.modal) this.close();
    });

    els.openFileBtn.addEventListener("click", () => this.openFilePicker());
    els.switchBtn.addEventListener("click", () => this._toggleLinkedView());
    if (els.cropBtn) {
      els.cropBtn.addEventListener("click", () => {
        if (!this.data || !this.data.path || !this.app.cropModal) return;
        const kind = this.data.kind;
        const path = this.data.path;
        this.close();
        this.app.cropModal.open(kind, path);
      });
    }
    if (els.fullscreenBtn) {
      els.fullscreenBtn.addEventListener("click", () => this.toggleFullscreen());
    }
    if (els.hudToggleBtn) {
      els.hudToggleBtn.addEventListener("click", () => this.toggleHud());
    }
    document.addEventListener("fullscreenchange", () => {
      if (!document.fullscreenElement && this.isFullscreen) {
        this._applyFullscreenClasses(false);
        this._syncCanvasSize();
        if (this.data) this.fitToView();
      }
    });

    for (const swatch of els.swatches) {
      swatch.addEventListener("click", () => {
        this._setSurface(swatch.dataset.surface || "studio", swatch);
      });
    }
    els.customColor.addEventListener("input", () => {
      this.customColor = els.customColor.value;
      this._setSurface(this.customColor, null);
    });

    els.gridToggle.addEventListener("click", () => {
      this.showGrid = !this.showGrid;
      els.gridToggle.classList.toggle("active", this.showGrid);
      this.render();
    });

    els.glossToggle.addEventListener("click", () => {
      this.showGloss = !this.showGloss;
      els.glossToggle.classList.toggle("active", this.showGloss);
      els.glossOverlay.classList.toggle("visible", this.showGloss);
    });
    els.glossOverlay.classList.toggle("visible", this.showGloss);

    els.zoomOutBtn.addEventListener("click", () => this.zoomBy(1 / 1.25));
    els.zoomInBtn.addEventListener("click", () => this.zoomBy(1.25));
    els.zoomReadoutBtn.addEventListener("click", () => this.setZoomCentered(1.0));
    els.zoomFitBtn.addEventListener("click", () => this.fitToView());

    els.viewport.addEventListener("wheel", (e) => this._onWheel(e), { passive: false });
    els.viewport.addEventListener("pointerdown", (e) => this._onPointerDown(e));
    els.viewport.addEventListener("pointermove", (e) => this._onPointerMove(e));
    els.viewport.addEventListener("pointerup", (e) => this._onPointerUp(e));
    els.viewport.addEventListener("pointercancel", (e) => this._onPointerUp(e));
    els.viewport.addEventListener("pointerleave", () => {
      if (!this.isDragging) els.coords.textContent = "X: — , Y: —";
    });
    els.viewport.addEventListener("dblclick", (e) => this._onDoubleClick(e));

    els.layerSlider.addEventListener("input", () => {
      const next = Number(els.layerSlider.value) || 0;
      this.visibleLayers = next;
      this._updateLayerReadout();
      if (this.sliderRaf) cancelAnimationFrame(this.sliderRaf);
      this.sliderRaf = requestAnimationFrame(() => {
        this.sliderRaf = null;
        this._rebuildOffscreenCanvas();
        this.render();
      });
    });

    window.addEventListener("keydown", (e) => this._onKeyDown(e));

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

  _setSurface(surfaceValue, activeSwatch) {
    this.surface = surfaceValue;
    for (const sw of this.els.swatches) {
      sw.classList.toggle("active", sw === activeSwatch);
    }
    this.render();
  }

  async openFilePicker() {
    const res = await callApi("pick_preview_file");
    if (res && res.ok && res.path) {
      await this.open(res.kind, res.path, { forceImage: res.kind === "image" });
    }
  }

  async open(kind, path, options = {}) {
    if (!path) {
      await this.openFilePicker();
      return;
    }

    const token = ++this.loadToken;
    this.isOpen = true;
    this.els.modal.classList.add("open");
    if (options.fullscreen) {
      this.toggleFullscreen(true, { skipFit: true });
    }
    this.els.loading.style.display = "block";
    this._syncCanvasSize();

    if (!options.preserveLinks) {
      this.linkedSourcePath = kind === "image" ? path : null;
      this.linkedJsonPath = kind === "json" ? path : null;
    }

    const res = await callApi("get_ingame_preview_data", kind, path);
    if (token !== this.loadToken || !this.isOpen) return;

    if (!res || !res.ok) {
      this.els.loading.style.display = "none";
      this.els.filename.textContent = (res && res.error) || this.app.tr("preview_unavailable");
      this.els.filename.style.display = "inline-flex";
      this.els.meta.style.display = "none";
      this.data = null;
      this.render();
      return;
    }

    if (kind === "image" && res.linked_json && !options.forceImage) {
      this.linkedSourcePath = path;
      this.linkedJsonPath = res.linked_json;
      await this.open("json", res.linked_json, { preserveLinks: true });
      return;
    }

    await this._applyLoadedData(res, token);
  }

  async _applyLoadedData(res, token) {
    this.data = res;
    this.offscreenCanvas = null;
    this.rasterImage = null;
    this.isSettledHighZoom = false;

    const { els } = this;
    els.filename.textContent = res.name || "";
    els.filename.style.display = res.name ? "inline-flex" : "none";
    if (els.cropBtn) {
      els.cropBtn.style.display = res.path ? "inline-flex" : "none";
    }

    const dims = res.width && res.height ? `${res.width}×${res.height}` : "";
    const layers = typeof res.layer_count === "number" && res.layer_count > 0 ? `${res.layer_count} layers` : "";
    const metaText = [dims, layers].filter(Boolean).join(" • ");
    els.meta.textContent = metaText;
    els.meta.style.display = metaText ? "inline-flex" : "none";

    if (this.linkedSourcePath && this.linkedJsonPath) {
      const showingJson = res.kind === "json";
      els.switchBtn.textContent = this.app.tr(showingJson ? "preview_switch_source" : "preview_switch_json");
      els.switchBtn.style.display = "inline-flex";
    } else {
      els.switchBtn.style.display = "none";
    }

    if (res.mode === "vector") {
      this.visibleLayers = res.layer_count || 0;
      els.layerSlider.min = "0";
      els.layerSlider.max = String(this.visibleLayers);
      els.layerSlider.value = String(this.visibleLayers);
      els.layerBar.style.display = "flex";
      this._updateLayerReadout();
      this._rebuildOffscreenCanvas();
      els.loading.style.display = "none";
      this.fitToView();
      return;
    }

    els.layerBar.style.display = "none";
    const img = new Image();
    img.onload = () => {
      if (token !== this.loadToken || !this.isOpen) return;
      this.rasterImage = img;
      if (!this.data.width || !this.data.height) {
        this.data.width = img.naturalWidth || 1;
        this.data.height = img.naturalHeight || 1;
      }
      els.loading.style.display = "none";
      this.fitToView();
    };
    img.onerror = () => {
      if (token !== this.loadToken || !this.isOpen) return;
      els.loading.style.display = "none";
      this.render();
    };
    img.src = res.data_url;
  }

  async _toggleLinkedView() {
    if (!this.data || !this.linkedSourcePath || !this.linkedJsonPath) return;
    if (this.data.kind === "json") {
      await this.open("image", this.linkedSourcePath, { forceImage: true, preserveLinks: true });
    } else {
      await this.open("json", this.linkedJsonPath, { preserveLinks: true });
    }
  }

  _applyFullscreenClasses(active) {
    this.isFullscreen = Boolean(active);
    this.els.modal.classList.toggle("is-fullscreen", this.isFullscreen);
    if (this.els.modalDialog) {
      this.els.modalDialog.classList.toggle("is-fullscreen", this.isFullscreen);
    }
    if (this.els.fullscreenBtn) {
      this.els.fullscreenBtn.classList.toggle("active", this.isFullscreen);
    }
    if (!this.isFullscreen && this.hudHidden) {
      this.toggleHud(false);
    }
  }

  async toggleFullscreen(force, opts = {}) {
    const next = typeof force === "boolean" ? force : !this.isFullscreen;
    this._applyFullscreenClasses(next);
    try {
      if (next && !document.fullscreenElement && this.els.modal.requestFullscreen) {
        await this.els.modal.requestFullscreen();
      } else if (!next && document.fullscreenElement && document.exitFullscreen) {
        await document.exitFullscreen();
      }
    } catch (_) {
      // Fallback: CSS 100vw x 100vh fullscreen inside window
    }
    requestAnimationFrame(() => {
      this._syncCanvasSize();
      if (!opts.skipFit && this.data) {
        this.fitToView();
      }
    });
  }

  toggleHud(force) {
    this.hudHidden = typeof force === "boolean" ? force : !this.hudHidden;
    if (this.els.modalDialog) {
      this.els.modalDialog.classList.toggle("hud-hidden", this.hudHidden);
    }
    if (this.els.hudToggleBtn) {
      this.els.hudToggleBtn.classList.toggle("active", this.hudHidden);
    }
    requestAnimationFrame(() => {
      this._syncCanvasSize();
      if (this.data) this.fitToView();
    });
  }

  close() {
    this.isOpen = false;
    this.isDragging = false;
    this.els.viewport.classList.remove("dragging");
    if (this.isFullscreen) {
      this.toggleFullscreen(false, { skipFit: true });
    }
    this.els.modal.classList.remove("open");
    if (this.crispTimer) {
      clearTimeout(this.crispTimer);
      this.crispTimer = null;
    }
  }

  _updateLayerReadout() {
    const total = this.data ? this.data.layer_count || 0 : 0;
    this.els.layerReadout.textContent = `${this.visibleLayers} / ${total}`;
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

  _viewportMetrics() {
    const rect = this.els.viewport.getBoundingClientRect();
    return {
      width: Math.max(1, rect.width),
      height: Math.max(1, rect.height),
      dpr: window.devicePixelRatio || 1,
    };
  }

  fitToView() {
    if (!this.data || !this.data.width || !this.data.height) {
      this.zoom = 1.0;
      this.fitZoom = 1.0;
      this.panX = 0;
      this.panY = 0;
      this._updateZoomReadout();
      this.render();
      return;
    }
    const vp = this._viewportMetrics();
    const pad = 40;
    const availW = Math.max(40, vp.width - pad);
    const availH = Math.max(40, vp.height - pad);
    const fit = Math.min(availW / this.data.width, availH / this.data.height);
    this.fitZoom = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, fit));
    this.zoom = this.fitZoom;
    this.panX = (vp.width - this.data.width * this.zoom) / 2;
    this.panY = (vp.height - this.data.height * this.zoom) / 2;
    this._scheduleCrispPass();
    this._updateZoomReadout();
    this.render();
  }

  setZoomCentered(targetZoom) {
    const vp = this._viewportMetrics();
    this._zoomAtPoint(targetZoom, vp.width / 2, vp.height / 2);
  }

  zoomBy(factor) {
    const vp = this._viewportMetrics();
    this._zoomAtPoint(this.zoom * factor, vp.width / 2, vp.height / 2);
  }

  _zoomAtPoint(nextZoom, vx, vy) {
    const clamped = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, nextZoom));
    if (Math.abs(clamped - this.zoom) < 1e-6) return;
    const worldX = (vx - this.panX) / this.zoom;
    const worldY = (vy - this.panY) / this.zoom;
    this.zoom = clamped;
    this.panX = vx - worldX * this.zoom;
    this.panY = vy - worldY * this.zoom;
    this.isSettledHighZoom = false;
    this._scheduleCrispPass();
    this._updateZoomReadout();
    this.render();
  }

  _updateZoomReadout() {
    this.els.zoomReadoutBtn.textContent = `${Math.round(this.zoom * 100)}%`;
  }

  _scheduleCrispPass() {
    if (this.crispTimer) {
      clearTimeout(this.crispTimer);
      this.crispTimer = null;
    }
    if (!this.data || this.data.mode !== "vector") return;
    if (this.zoom <= this.offscreenScale * 1.05) {
      this.isSettledHighZoom = false;
      return;
    }
    this.crispTimer = setTimeout(() => {
      this.crispTimer = null;
      if (this.isOpen && !this.isDragging && this.data && this.data.mode === "vector") {
        this.isSettledHighZoom = true;
        this.render();
      }
    }, 120);
  }

  _onWheel(e) {
    if (!this.isOpen || !this.data) return;
    e.preventDefault();
    const rect = this.els.viewport.getBoundingClientRect();
    const vx = e.clientX - rect.left;
    const vy = e.clientY - rect.top;
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    this._zoomAtPoint(this.zoom * factor, vx, vy);
  }

  _onPointerDown(e) {
    if (e.button !== 0 || !this.data) return;
    this.isDragging = true;
    this.isSettledHighZoom = false;
    this.dragStartX = e.clientX;
    this.dragStartY = e.clientY;
    this.dragOriginPanX = this.panX;
    this.dragOriginPanY = this.panY;
    this.els.viewport.classList.add("dragging");
    try {
      this.els.viewport.setPointerCapture(e.pointerId);
    } catch (_) {
      // Ignore synthetic pointer events without active pointerId
    }
  }

  _onPointerMove(e) {
    const rect = this.els.viewport.getBoundingClientRect();
    const vx = e.clientX - rect.left;
    const vy = e.clientY - rect.top;

    if (this.isDragging) {
      this.panX = this.dragOriginPanX + (e.clientX - this.dragStartX);
      this.panY = this.dragOriginPanY + (e.clientY - this.dragStartY);
      this.render();
    }

    if (this.data && this.data.width && this.data.height) {
      const wx = Math.floor((vx - this.panX) / this.zoom);
      const wy = Math.floor((vy - this.panY) / this.zoom);
      if (wx >= 0 && wy >= 0 && wx < this.data.width && wy < this.data.height) {
        this.els.coords.textContent = `X: ${wx} , Y: ${wy}`;
      } else {
        this.els.coords.textContent = "X: — , Y: —";
      }
    }
  }

  _onPointerUp(e) {
    if (!this.isDragging) return;
    this.isDragging = false;
    this.els.viewport.classList.remove("dragging");
    try {
      this.els.viewport.releasePointerCapture(e.pointerId);
    } catch (_) {
      // Ignore
    }
    this._scheduleCrispPass();
  }

  _onDoubleClick(e) {
    if (!this.isOpen || !this.data) return;
    const rect = this.els.viewport.getBoundingClientRect();
    const vx = e.clientX - rect.left;
    const vy = e.clientY - rect.top;
    if (this.zoom < this.fitZoom * 1.5) {
      this._zoomAtPoint(Math.max(2.0, this.fitZoom * 2.5), vx, vy);
    } else {
      this.fitToView();
    }
  }

  _onKeyDown(e) {
    if (!this.isOpen) return;
    const tag = (e.target && e.target.tagName) || "";
    if (tag === "INPUT" && e.target.type !== "range") return;

    if (e.key === "Escape") {
      e.preventDefault();
      if (this.isFullscreen) {
        this.toggleFullscreen(false);
      } else {
        this.close();
      }
    } else if (e.key === "f" || e.key === "F") {
      e.preventDefault();
      this.toggleFullscreen();
    } else if (e.key === "h" || e.key === "H") {
      e.preventDefault();
      this.toggleHud();
    } else if (e.key === "+" || e.key === "=") {
      e.preventDefault();
      this.zoomBy(1.25);
    } else if (e.key === "-" || e.key === "_") {
      e.preventDefault();
      this.zoomBy(1 / 1.25);
    } else if (e.key === "0") {
      e.preventDefault();
      this.fitToView();
    } else if (e.key === "1") {
      e.preventDefault();
      this.setZoomCentered(1.0);
    } else if (e.key === "g" || e.key === "G") {
      e.preventDefault();
      this.els.gridToggle.click();
    }
  }

  _rebuildOffscreenCanvas() {
    if (!this.data || this.data.mode !== "vector") return;
    const w = Math.max(1, this.data.width);
    const h = Math.max(1, this.data.height);
    const maxDim = Math.max(w, h);
    const scale = maxDim > OFFSCREEN_MAX_DIM ? OFFSCREEN_MAX_DIM / maxDim : 1.0;
    this.offscreenScale = scale;

    const cw = Math.max(1, Math.round(w * scale));
    const ch = Math.max(1, Math.round(h * scale));
    if (!this.offscreenCanvas) {
      this.offscreenCanvas = document.createElement("canvas");
    }
    this.offscreenCanvas.width = cw;
    this.offscreenCanvas.height = ch;

    const octx = this.offscreenCanvas.getContext("2d");
    octx.clearRect(0, 0, cw, ch);
    octx.save();
    octx.scale(scale, scale);
    this._drawShapes(octx, this.visibleLayers, null);
    octx.restore();
  }

  _drawShapes(ctx, maxLayers, cullBounds) {
    const { width, height, background, shapes } = this.data;
    if (background && background.length >= 4 && background[3] > 0) {
      ctx.fillStyle = `rgba(${background[0]}, ${background[1]}, ${background[2]}, ${background[3] / 255})`;
      ctx.fillRect(0, 0, width, height);
    }

    const limit = Math.min(maxLayers, shapes ? shapes.length : 0);
    for (let i = 0; i < limit; i++) {
      const s = shapes[i];
      const type = s[0];
      const r = s[1];
      const g = s[2];
      const b = s[3];
      const a = s[4];
      if (a <= 0) continue;

      if (type === 1) {
        const x = s[5];
        const y = s[6];
        const w = s[7];
        const h = s[8];
        const x0 = x - w / 2;
        const y0 = y - h / 2;
        if (cullBounds) {
          if (x0 + w < cullBounds.minX || x0 > cullBounds.maxX || y0 + h < cullBounds.minY || y0 > cullBounds.maxY) {
            continue;
          }
        }
        ctx.fillStyle = a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${a / 255})`;
        ctx.fillRect(x0, y0, w, h);
      } else if (type === 2) {
        const x = s[5];
        const y = s[6];
        const w = s[7];
        const h = s[8];
        const rotDeg = s[9];
        const skew = s.length >= 11 ? Number(s[10]) || 0 : 0;
        if (cullBounds) {
          const bound = 0.5 * Math.hypot(w + Math.abs(skew) * h, h);
          if (x + bound < cullBounds.minX || x - bound > cullBounds.maxX || y + bound < cullBounds.minY || y - bound > cullBounds.maxY) {
            continue;
          }
        }
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate((rotDeg * Math.PI) / 180);
        if (skew) ctx.transform(1, 0, skew, 1, 0, 0);
        ctx.fillStyle = a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${a / 255})`;
        ctx.fillRect(-w / 2, -h / 2, w, h);
        ctx.restore();
      } else if (type === 4) {
        const x = s[5];
        const y = s[6];
        const w = s[7];
        const h = s[8];
        const rotDeg = s[9];
        const skew = s.length >= 11 ? Number(s[10]) || 0 : 0;
        if (cullBounds) {
          const bound = 0.5 * Math.hypot(w + Math.abs(skew) * h, h);
          if (x + bound < cullBounds.minX || x - bound > cullBounds.maxX || y + bound < cullBounds.minY || y - bound > cullBounds.maxY) {
            continue;
          }
        }
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate((rotDeg * Math.PI) / 180);
        if (skew) ctx.transform(1, 0, skew, 1, 0, 0);
        ctx.fillStyle = a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${a / 255})`;
        ctx.beginPath();
        ctx.moveTo(0, -h / 2);
        ctx.lineTo(w / 2, h / 2);
        ctx.lineTo(-w / 2, h / 2);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      } else if (type === 32) {
        const x = s[5];
        const y = s[6];
        const w = s[7];
        const h = s[8];
        const rotDeg = s[9];
        const skew = s.length >= 11 ? Number(s[10]) || 0 : 0;
        if (cullBounds) {
          const bound = 0.5 * Math.hypot(w + Math.abs(skew) * h, h);
          if (x + bound < cullBounds.minX || x - bound > cullBounds.maxX || y + bound < cullBounds.minY || y - bound > cullBounds.maxY) {
            continue;
          }
        }
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate((rotDeg * Math.PI) / 180);
        if (skew) ctx.transform(1, 0, skew, 1, 0, 0);
        ctx.scale(Math.max(0.5, w / 2), Math.max(0.5, h / 2));
        ctx.fillStyle = a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${a / 255})`;
        ctx.beginPath();
        ctx.moveTo(-1, -1);
        ctx.lineTo(1, -1);
        ctx.ellipse(0, -1, 1, 2, 0, 0, Math.PI, false);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      } else if (type === 64 || type === 65 || type === 66 || type === 67 || type === 68 || type === 69) {
        const x = s[5];
        const y = s[6];
        const w = s[7];
        const h = s[8];
        const rotDeg = s[9];
        const skew = s.length >= 11 && type !== 68 ? Number(s[10]) || 0 : 0;
        if (cullBounds) {
          const bound = 0.5 * Math.hypot(w + Math.abs(skew) * h, h);
          if (x + bound < cullBounds.minX || x - bound > cullBounds.maxX || y + bound < cullBounds.minY || y - bound > cullBounds.maxY) {
            continue;
          }
        }
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate((rotDeg * Math.PI) / 180);
        if (skew) ctx.transform(1, 0, skew, 1, 0, 0);
        ctx.scale(Math.max(0.5, w / 2), Math.max(0.5, h / 2));
        if (type === 68) {
          const grad = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
          grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, ${a / 255})`);
          grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
          ctx.fillStyle = grad;
          ctx.beginPath();
          ctx.arc(0, 0, 1, 0, Math.PI * 2);
          ctx.fill();
        } else if (type === 69) {
          const grad = ctx.createLinearGradient(0, -1, 0, 1);
          grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, ${a / 255})`);
          grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
          ctx.fillStyle = grad;
          ctx.fillRect(-1, -1, 2, 2);
        } else {
          ctx.fillStyle = a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${a / 255})`;
          ctx.beginPath();
          if (type === 64) {
            ctx.moveTo(-1, -1);
            ctx.lineTo(1, 1);
            ctx.lineTo(-1, 1);
          } else if (type === 65) {
            ctx.moveTo(-1, -1);
            ctx.arc(-1, -1, 2, 0, Math.PI * 0.5, false);
          } else if (type === 66) {
            ctx.moveTo(-1, 1);
            ctx.lineTo(-1, -1);
            ctx.arc(1, -1, 2, Math.PI, Math.PI * 0.5, true);
          } else {
            const rIn = 2.0 * (83.5 / 128.5);
            ctx.arc(-1, -1, 2, 0, Math.PI * 0.5, false);
            ctx.arc(-1, -1, rIn, Math.PI * 0.5, 0, true);
          }
          ctx.closePath();
          ctx.fill();
        }
        ctx.restore();
      } else if (type === 16) {
        const x = s[5];
        const y = s[6];
        const w = s[7];
        const h = s[8];
        const rotDeg = s[9];
        const rx = Math.max(h, 0.5);
        const ry = Math.max(w, 0.5);
        if (cullBounds) {
          const bound = Math.max(rx, ry);
          if (x + bound < cullBounds.minX || x - bound > cullBounds.maxX || y + bound < cullBounds.minY || y - bound > cullBounds.maxY) {
            continue;
          }
        }
        const angle = ((-90 + rotDeg) * Math.PI) / 180;
        ctx.fillStyle = a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${a / 255})`;
        ctx.beginPath();
        ctx.ellipse(x, y, rx, ry, angle, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  _drawSurfaceBackground(ctx, vpW, vpH) {
    if (this.surface === "checker") {
      ctx.fillStyle = "#1c1e24";
      ctx.fillRect(0, 0, vpW, vpH);
      const tile = 20;
      ctx.fillStyle = "#292d36";
      for (let y = 0; y < vpH; y += tile) {
        for (let x = 0; x < vpW; x += tile) {
          if (((x / tile + y / tile) & 1) === 0) {
            ctx.fillRect(x, y, tile, tile);
          }
        }
      }
      return;
    }

    if (this.surface === "studio") {
      const grad = ctx.createRadialGradient(vpW * 0.5, vpH * 0.35, 20, vpW * 0.5, vpH * 0.5, Math.max(vpW, vpH) * 0.75);
      grad.addColorStop(0, "#272c38");
      grad.addColorStop(0.55, "#191c24");
      grad.addColorStop(1, "#0f1116");
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, vpW, vpH);
      return;
    }

    ctx.fillStyle = this.surface;
    ctx.fillRect(0, 0, vpW, vpH);
  }

  _drawEditorGrid(ctx, vpW, vpH) {
    const w = this.data.width;
    const h = this.data.height;
    const left = this.panX;
    const top = this.panY;
    const dispW = w * this.zoom;
    const dispH = h * this.zoom;

    ctx.save();
    ctx.beginPath();
    ctx.rect(left, top, dispW, dispH);
    ctx.clip();

    let step = 50;
    while (step * this.zoom < 18) step *= 2;
    while (step * this.zoom > 140 && step > 10) step /= 2;

    ctx.lineWidth = 1;
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.beginPath();
    for (let x = step; x < w; x += step) {
      const sx = Math.round(left + x * this.zoom) + 0.5;
      ctx.moveTo(sx, top);
      ctx.lineTo(sx, top + dispH);
    }
    for (let y = step; y < h; y += step) {
      const sy = Math.round(top + y * this.zoom) + 0.5;
      ctx.moveTo(left, sy);
      ctx.lineTo(left + dispW, sy);
    }
    ctx.stroke();

    // FH6 Editor center crosshairs
    const cx = Math.round(left + dispW / 2) + 0.5;
    const cy = Math.round(top + dispH / 2) + 0.5;
    ctx.strokeStyle = "rgba(66, 165, 255, 0.42)";
    ctx.beginPath();
    ctx.moveTo(cx, top);
    ctx.lineTo(cx, top + dispH);
    ctx.moveTo(left, cy);
    ctx.lineTo(left + dispW, cy);
    ctx.stroke();
    ctx.restore();

    // Crisp 1px vinyl boundary border
    ctx.save();
    ctx.strokeStyle = "rgba(255, 255, 255, 0.35)";
    ctx.lineWidth = 1;
    ctx.strokeRect(Math.round(left) + 0.5, Math.round(top) + 0.5, Math.round(dispW), Math.round(dispH));
    ctx.restore();
  }

  render() {
    if (!this.ctx || !this.isOpen) return;
    this._syncCanvasSize();
    const vp = this._viewportMetrics();
    const ctx = this.ctx;

    ctx.save();
    ctx.setTransform(vp.dpr, 0, 0, vp.dpr, 0, 0);
    this._drawSurfaceBackground(ctx, vp.width, vp.height);

    if (!this.data || !this.data.width || !this.data.height) {
      ctx.restore();
      return;
    }

    const dispW = this.data.width * this.zoom;
    const dispH = this.data.height * this.zoom;

    // Subtle drop shadow under vinyl surface
    ctx.save();
    ctx.shadowColor = "rgba(0, 0, 0, 0.55)";
    ctx.shadowBlur = 24;
    ctx.shadowOffsetY = 8;
    ctx.fillStyle = "rgba(0, 0, 0, 0.01)";
    ctx.fillRect(this.panX, this.panY, dispW, dispH);
    ctx.restore();

    ctx.save();
    ctx.beginPath();
    ctx.rect(this.panX, this.panY, dispW, dispH);
    ctx.clip();

    if (this.data.mode === "vector") {
      if (this.isSettledHighZoom && !this.isDragging && this.zoom > this.offscreenScale * 1.05) {
        const cullBounds = {
          minX: -this.panX / this.zoom - 4,
          minY: -this.panY / this.zoom - 4,
          maxX: (vp.width - this.panX) / this.zoom + 4,
          maxY: (vp.height - this.panY) / this.zoom + 4,
        };
        ctx.save();
        ctx.translate(this.panX, this.panY);
        ctx.scale(this.zoom, this.zoom);
        this._drawShapes(ctx, this.visibleLayers, cullBounds);
        ctx.restore();
      } else if (this.offscreenCanvas) {
        ctx.imageSmoothingEnabled = this.zoom < 4.0;
        ctx.drawImage(this.offscreenCanvas, this.panX, this.panY, dispW, dispH);
      }
    } else if (this.rasterImage) {
      ctx.imageSmoothingEnabled = this.zoom < 3.0;
      ctx.drawImage(this.rasterImage, this.panX, this.panY, dispW, dispH);
    }
    ctx.restore();

    if (this.showGrid) {
      this._drawEditorGrid(ctx, vp.width, vp.height);
    }

    ctx.restore();
  }
}
