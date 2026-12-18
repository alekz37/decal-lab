import { callApi, onEvent } from "../bridge.js";

export class RegionTab {
  constructor(app) {
    this.app = app;
    this.imagePath = null;
    this.imageWidth = 0;
    this.imageHeight = 0;
    this.bgImage = null;
    this.previewUrl = "";
    this.heatmapUrl = "";
    this.baseJsonPath = "";
    this.viewMode = "original"; // original | preview | heatmap
    this.tool = "rect"; // rect | ellipse | brush | polygon
    this.excludeMode = false;
    this.rotation = 0;
    this.brushSize = 28;
    this.shapes = []; // stored in canvas pixel coordinates (bgImage.naturalWidth x naturalHeight)
    this.selectedIdx = -1;
    this.selectedCheckpointIdx = -1;
    this.regionState = null;

    this._drawing = false;
    this._draggingShape = false;
    this._dragOffset = { x: 0, y: 0 };
    this._startPt = null;
    this._draftShape = null;
    this._polyPoints = [];

    this.els = {
      pickImageBtn: document.getElementById("reg-pick-image-btn"),
      imageInfo: document.getElementById("reg-image-info"),
      profileSelect: document.getElementById("reg-profile-select"),
      profileDesc: document.getElementById("reg-profile-desc"),
      totalBudget: document.getElementById("reg-total-budget"),
      firstLayers: document.getElementById("reg-first-layers"),
      regionLayers: document.getElementById("reg-region-layers"),
      remainingPill: document.getElementById("reg-remaining-pill"),
      excludeToggle: document.getElementById("reg-exclude-toggle"),
      toolSeg: document.getElementById("reg-tool-seg"),
      rotationRange: document.getElementById("reg-rotation-range"),
      rotationVal: document.getElementById("reg-rotation-val"),
      brushRange: document.getElementById("reg-brush-range"),
      brushVal: document.getElementById("reg-brush-val"),
      toggleSelectedBtn: document.getElementById("reg-toggle-selected-btn"),
      clearSelectedBtn: document.getElementById("reg-clear-selected-btn"),
      clearAllBtn: document.getElementById("reg-clear-all-btn"),
      checkpointList: document.getElementById("reg-checkpoint-list"),
      restoreBtn: document.getElementById("reg-restore-btn"),
      saveJsonBtn: document.getElementById("reg-save-json-btn"),
      openFolderBtn: document.getElementById("reg-open-folder-btn"),
      firstPassBtn: document.getElementById("reg-first-pass-btn"),
      paintBtn: document.getElementById("reg-paint-btn"),
      stopBtn: document.getElementById("reg-stop-btn"),
      viewSeg: document.getElementById("reg-view-seg"),
      openPreviewBtn: document.getElementById("reg-open-preview-btn"),
      expandPreviewBtn: document.getElementById("reg-expand-preview-btn"),
      canvas: document.getElementById("reg-canvas"),
      stageImg: document.getElementById("reg-stage-img"),
      stageEmpty: document.getElementById("reg-stage-empty"),
    };

    this.ctx = this.els.canvas ? this.els.canvas.getContext("2d") : null;
    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;
    els.pickImageBtn.addEventListener("click", () => this.pickImage());
    els.profileSelect.addEventListener("change", () => this.syncProfileDescription());

    els.excludeToggle.addEventListener("change", () => {
      this.excludeMode = els.excludeToggle.checked;
    });

    els.toolSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        this.tool = btn.dataset.tool || "rect";
        this._polyPoints = [];
        this._draftShape = null;
        els.toolSeg.querySelectorAll(".segmented-btn").forEach((b) => {
          b.classList.toggle("active", b === btn);
        });
        this.redraw();
      });
    });

    els.rotationRange.addEventListener("input", () => {
      this.rotation = parseInt(els.rotationRange.value, 10) || 0;
      els.rotationVal.textContent = `${this.rotation}°`;
      if (this.selectedIdx >= 0 && this.shapes[this.selectedIdx]) {
        const s = this.shapes[this.selectedIdx];
        if (s.tool === "rect" || s.tool === "ellipse") {
          s.rotation = this.rotation;
          this.redraw();
        }
      }
    });

    els.brushRange.addEventListener("input", () => {
      this.brushSize = parseInt(els.brushRange.value, 10) || 28;
      els.brushVal.textContent = `${this.brushSize} px`;
    });

    els.toggleSelectedBtn.addEventListener("click", () => {
      if (this.selectedIdx >= 0 && this.shapes[this.selectedIdx]) {
        this.shapes[this.selectedIdx].exclude = !this.shapes[this.selectedIdx].exclude;
        this.redraw();
      }
    });

    els.clearSelectedBtn.addEventListener("click", () => {
      if (this.selectedIdx >= 0 && this.shapes[this.selectedIdx]) {
        this.shapes.splice(this.selectedIdx, 1);
        this.selectedIdx = -1;
        this.redraw();
        this.updateButtons();
      }
    });

    els.clearAllBtn.addEventListener("click", () => {
      this.shapes = [];
      this._polyPoints = [];
      this._draftShape = null;
      this.selectedIdx = -1;
      this.redraw();
      this.updateButtons();
    });

    els.viewSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => this.setViewMode(btn.dataset.view || "original"));
    });

    els.firstPassBtn.addEventListener("click", () => this.startFirstPass());
    els.paintBtn.addEventListener("click", () => this.startRegionPass());
    els.stopBtn.addEventListener("click", () => callApi("region_stop"));
    els.restoreBtn.addEventListener("click", () => this.restoreCheckpoint());
    els.saveJsonBtn.addEventListener("click", () => callApi("region_save_result_json"));
    els.openFolderBtn.addEventListener("click", () => callApi("region_open_result_folder"));
    els.openPreviewBtn.addEventListener("click", () => this.openInGamePreview());
    if (els.expandPreviewBtn) {
      els.expandPreviewBtn.addEventListener("click", () => this.openInGamePreview({ fullscreen: true }));
    }

    this._bindCanvasEvents();

    onEvent("files_dropped", (data) => {
      if (this.app.activeTab === "region" && data && data.images && data.images.length) {
        this.loadImagePath(data.images[0]);
      }
    });

    onEvent("region_preview", (data) => {
      if (data && data.data_url) {
        this.previewUrl = data.data_url;
        if (this.viewMode === "preview") {
          this.renderStage();
        }
      }
    });

    onEvent("region_done", (data) => {
      if (!data) return;
      if (data.preview_data_url) this.previewUrl = data.preview_data_url;
      if (data.heatmap_data_url) this.heatmapUrl = data.heatmap_data_url;
      if (data.state) this.applyRegionState(data.state);
      if (data.ok && this.previewUrl) {
        this.setViewMode("preview");
      }
      this.updateButtons();
    });
  }

  _bindCanvasEvents() {
    const canvas = this.els.canvas;
    if (!canvas) return;

    canvas.addEventListener("mousedown", (e) => {
      if (!this.bgImage || this.viewMode !== "original") return;
      const pt = this._canvasCoords(e);

      if (this.tool === "polygon") {
        if (e.button === 2) {
          this._finishPolygon();
          return;
        }
        this._polyPoints.push(pt.x, pt.y);
        this.redraw();
        return;
      }

      // Check if clicking inside an existing shape to select/move
      const hitIdx = this._hitTest(pt.x, pt.y);
      if (hitIdx >= 0 && !e.shiftKey) {
        this.selectedIdx = hitIdx;
        const s = this.shapes[hitIdx];
        if (s.tool === "rect" || s.tool === "ellipse") {
          this.rotation = s.rotation || 0;
          this.els.rotationRange.value = String(this.rotation);
          this.els.rotationVal.textContent = `${this.rotation}°`;
        }
        this._draggingShape = true;
        this._dragOffset = { x: pt.x, y: pt.y };
        this.redraw();
        this.updateButtons();
        return;
      }

      this.selectedIdx = -1;
      this._drawing = true;
      this._startPt = pt;
      if (this.tool === "brush") {
        this._draftShape = {
          tool: "brush",
          coords: [pt.x, pt.y],
          brush_size: this.brushSize,
          rotation: 0,
          exclude: this.excludeMode,
        };
      } else {
        this._draftShape = {
          tool: this.tool,
          coords: [pt.x, pt.y, pt.x, pt.y],
          rotation: this.rotation,
          exclude: this.excludeMode,
        };
      }
      this.redraw();
    });

    canvas.addEventListener("mousemove", (e) => {
      if (!this.bgImage || this.viewMode !== "original") return;
      const pt = this._canvasCoords(e);

      if (this._draggingShape && this.selectedIdx >= 0) {
        const dx = pt.x - this._dragOffset.x;
        const dy = pt.y - this._dragOffset.y;
        this._dragOffset = pt;
        const s = this.shapes[this.selectedIdx];
        for (let i = 0; i < s.coords.length; i += 2) {
          s.coords[i] += dx;
          s.coords[i + 1] += dy;
        }
        this.redraw();
        return;
      }

      if (!this._drawing || !this._draftShape) return;
      if (this.tool === "brush") {
        this._draftShape.coords.push(pt.x, pt.y);
      } else {
        this._draftShape.coords[2] = pt.x;
        this._draftShape.coords[3] = pt.y;
      }
      this.redraw();
    });

    window.addEventListener("mouseup", () => {
      if (this._draggingShape) {
        this._draggingShape = false;
      }
      if (!this._drawing || !this._draftShape) return;
      this._drawing = false;
      const s = this._draftShape;
      this._draftShape = null;

      let valid = true;
      if (s.tool === "rect" || s.tool === "ellipse") {
        const w = Math.abs(s.coords[2] - s.coords[0]);
        const h = Math.abs(s.coords[3] - s.coords[1]);
        valid = w >= 4 && h >= 4;
        if (valid) {
          s.coords = [
            Math.min(s.coords[0], s.coords[2]),
            Math.min(s.coords[1], s.coords[3]),
            Math.max(s.coords[0], s.coords[2]),
            Math.max(s.coords[1], s.coords[3]),
          ];
        }
      }
      if (valid) {
        this.shapes.push(s);
        this.selectedIdx = this.shapes.length - 1;
      }
      this.redraw();
      this.updateButtons();
    });

    canvas.addEventListener("dblclick", () => {
      if (this.tool === "polygon" && this._polyPoints.length >= 6) {
        this._finishPolygon();
      }
    });

    canvas.addEventListener("contextmenu", (e) => {
      if (this.tool === "polygon" && this._polyPoints.length >= 6) {
        e.preventDefault();
        this._finishPolygon();
      }
    });
  }

  _finishPolygon() {
    if (this._polyPoints.length >= 6) {
      this.shapes.push({
        tool: "polygon",
        coords: [...this._polyPoints],
        rotation: 0,
        exclude: this.excludeMode,
      });
      this.selectedIdx = this.shapes.length - 1;
    }
    this._polyPoints = [];
    this.redraw();
    this.updateButtons();
  }

  _canvasCoords(e) {
    const rect = this.els.canvas.getBoundingClientRect();
    const scaleX = this.els.canvas.width / Math.max(1, rect.width);
    const scaleY = this.els.canvas.height / Math.max(1, rect.height);
    return {
      x: Math.max(0, Math.min(this.els.canvas.width, (e.clientX - rect.left) * scaleX)),
      y: Math.max(0, Math.min(this.els.canvas.height, (e.clientY - rect.top) * scaleY)),
    };
  }

  _hitTest(x, y) {
    for (let i = this.shapes.length - 1; i >= 0; i--) {
      const s = this.shapes[i];
      let minX = Infinity;
      let minY = Infinity;
      let maxX = -Infinity;
      let maxY = -Infinity;
      for (let j = 0; j < s.coords.length; j += 2) {
        minX = Math.min(minX, s.coords[j]);
        maxX = Math.max(maxX, s.coords[j]);
        minY = Math.min(minY, s.coords[j + 1]);
        maxY = Math.max(maxY, s.coords[j + 1]);
      }
      const pad = s.tool === "brush" ? (s.brush_size || 20) / 2 : 6;
      if (x >= minX - pad && x <= maxX + pad && y >= minY - pad && y <= maxY + pad) {
        return i;
      }
    }
    return -1;
  }

  render() {
    this.renderProfiles();
    this.renderCheckpoints();
    this.renderStage();
    this.updateButtons();
  }

  renderProfiles() {
    const { profileSelect } = this.els;
    const settings = this.app.state.settings || [];
    profileSelect.innerHTML = "";
    for (const s of settings) {
      const opt = document.createElement("option");
      opt.value = s.label;
      opt.textContent = s.label;
      profileSelect.appendChild(opt);
    }
    if (this.app.state.selected_profile_label) {
      profileSelect.value = this.app.state.selected_profile_label;
    }
    this.syncProfileDescription();
  }

  syncProfileDescription() {
    const label = this.els.profileSelect.value;
    const item = (this.app.state.settings || []).find((s) => s.label === label);
    this.els.profileDesc.textContent = item ? item.description : "";
  }

  async pickImage() {
    const res = await callApi("region_pick_image");
    if (res && res.ok) {
      this._onImageLoaded(res);
    }
  }

  async loadImagePath(path) {
    const res = await callApi("region_set_image", path);
    if (res && res.ok) {
      this._onImageLoaded(res);
    }
  }

  _onImageLoaded(res) {
    this.imagePath = res.path;
    this.imageWidth = res.width || 0;
    this.imageHeight = res.height || 0;
    this.previewUrl = "";
    this.heatmapUrl = "";
    this.baseJsonPath = "";
    this.shapes = [];
    this._polyPoints = [];
    this.selectedIdx = -1;
    this.els.imageInfo.textContent = `${res.name} (${this.imageWidth}×${this.imageHeight})`;

    const img = new Image();
    img.onload = () => {
      this.bgImage = img;
      this.els.canvas.width = img.naturalWidth;
      this.els.canvas.height = img.naturalHeight;
      this.setViewMode("original");
      this.redraw();
    };
    img.src = res.data_url;

    if (res.state) {
      this.applyRegionState(res.state);
    }
    this.updateButtons();
  }

  applyRegionState(state) {
    this.regionState = state;
    this.baseJsonPath = state.base_json || "";
    const remText = state.is_first_pass_done
      ? `${this.app.tr("region_remaining")}: ${state.remaining} / ${state.total_budget}`
      : `${this.app.tr("region_remaining")}: —`;
    this.els.remainingPill.textContent = remText;
    this.renderCheckpoints();
    this.updateButtons();
  }

  renderCheckpoints() {
    const list = this.els.checkpointList;
    list.innerHTML = "";
    const cps = (this.regionState && this.regionState.checkpoints) || [];
    const activeIdx = this.regionState ? this.regionState.active_checkpoint_index : -1;
    if (!cps.length) {
      const empty = document.createElement("div");
      empty.className = "muted-text";
      empty.style.padding = "6px 8px";
      empty.textContent = "No passes completed yet.";
      list.appendChild(empty);
      return;
    }

    cps.forEach((cp, idx) => {
      const row = document.createElement("div");
      const isSelected = idx === this.selectedCheckpointIdx;
      const isActive = idx === activeIdx;
      row.className = `queue-item${isSelected || (this.selectedCheckpointIdx < 0 && isActive) ? " selected" : ""}`;
      const label = document.createElement("span");
      label.className = "queue-item-name";
      const kind = cp.mask ? "region" : "first pass";
      const activeTag = isActive ? ` • ${this.app.tr("region_checkpoint_active")}` : "";
      label.textContent = `Pass ${cp.pass_num || idx + 1} (att ${cp.attempt || 1}): ${cp.layers || 0} layers — ${kind}${activeTag}`;
      row.appendChild(label);
      row.addEventListener("click", () => {
        this.selectedCheckpointIdx = idx;
        this.renderCheckpoints();
        this.updateButtons();
      });
      list.appendChild(row);
    });
  }

  setViewMode(mode) {
    this.viewMode = mode;
    this.els.viewSeg.querySelectorAll(".segmented-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.view === mode);
    });
    this.renderStage();
  }

  renderStage() {
    const { canvas, stageImg, stageEmpty } = this.els;
    canvas.classList.remove("visible");
    stageImg.classList.remove("visible");
    stageEmpty.style.display = "block";

    if (this.viewMode === "original") {
      if (this.bgImage) {
        canvas.classList.add("visible");
        stageEmpty.style.display = "none";
        this.redraw();
      }
      return;
    }

    const src = this.viewMode === "heatmap" ? this.heatmapUrl : this.previewUrl;
    if (src) {
      stageImg.src = src;
      stageImg.classList.add("visible");
      stageEmpty.style.display = "none";
    } else {
      stageEmpty.textContent =
        this.viewMode === "heatmap"
          ? "Run a pass to generate an error heatmap."
          : "Run first pass to preview.";
    }
  }

  redraw() {
    const { ctx, els } = this;
    if (!ctx || !this.bgImage) return;
    ctx.clearRect(0, 0, els.canvas.width, els.canvas.height);
    ctx.drawImage(this.bgImage, 0, 0, els.canvas.width, els.canvas.height);

    const drawShape = (s, isSelected, isDraft = false) => {
      ctx.save();
      const stroke = s.exclude ? "#ff453a" : "#30d158";
      const fill = s.exclude ? "rgba(255, 69, 58, 0.24)" : "rgba(48, 209, 88, 0.22)";
      ctx.strokeStyle = isSelected ? "#0a84ff" : stroke;
      ctx.fillStyle = fill;
      ctx.lineWidth = isSelected ? 3 : 2;
      if (isDraft) ctx.setLineDash([6, 4]);

      if (s.tool === "rect" && s.coords.length >= 4) {
        const [x1, y1, x2, y2] = s.coords;
        const cx = (x1 + x2) / 2;
        const cy = (y1 + y2) / 2;
        const w = x2 - x1;
        const h = y2 - y1;
        ctx.translate(cx, cy);
        ctx.rotate(((s.rotation || 0) * Math.PI) / 180);
        ctx.fillRect(-w / 2, -h / 2, w, h);
        ctx.strokeRect(-w / 2, -h / 2, w, h);
      } else if (s.tool === "ellipse" && s.coords.length >= 4) {
        const [x1, y1, x2, y2] = s.coords;
        const cx = (x1 + x2) / 2;
        const cy = (y1 + y2) / 2;
        const rx = Math.abs(x2 - x1) / 2;
        const ry = Math.abs(y2 - y1) / 2;
        ctx.beginPath();
        ctx.ellipse(cx, cy, Math.max(1, rx), Math.max(1, ry), ((s.rotation || 0) * Math.PI) / 180, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      } else if (s.tool === "brush" && s.coords.length >= 2) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = s.brush_size || 24;
        ctx.strokeStyle = s.exclude ? "rgba(255, 69, 58, 0.48)" : "rgba(48, 209, 88, 0.45)";
        ctx.beginPath();
        ctx.moveTo(s.coords[0], s.coords[1]);
        for (let i = 2; i < s.coords.length; i += 2) {
          ctx.lineTo(s.coords[i], s.coords[i + 1]);
        }
        ctx.stroke();
      } else if (s.tool === "polygon" && s.coords.length >= 4) {
        ctx.beginPath();
        ctx.moveTo(s.coords[0], s.coords[1]);
        for (let i = 2; i < s.coords.length; i += 2) {
          ctx.lineTo(s.coords[i], s.coords[i + 1]);
        }
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      }
      ctx.restore();
    };

    this.shapes.forEach((s, idx) => drawShape(s, idx === this.selectedIdx));
    if (this._draftShape) {
      drawShape(this._draftShape, false, true);
    }
    if (this._polyPoints.length >= 2) {
      ctx.save();
      ctx.strokeStyle = this.excludeMode ? "#ff453a" : "#30d158";
      ctx.lineWidth = 2;
      ctx.setLineDash([5, 4]);
      ctx.beginPath();
      ctx.moveTo(this._polyPoints[0], this._polyPoints[1]);
      for (let i = 2; i < this._polyPoints.length; i += 2) {
        ctx.lineTo(this._polyPoints[i], this._polyPoints[i + 1]);
      }
      ctx.stroke();
      ctx.restore();
    }
  }

  updateButtons() {
    const running = Boolean(this.regionState && this.regionState.running);
    const firstDone = Boolean(this.regionState && this.regionState.is_first_pass_done);
    const hasImg = Boolean(this.imagePath);
    this.els.firstPassBtn.disabled = !hasImg || running;
    this.els.paintBtn.disabled = !firstDone || !this.shapes.length || running;
    this.els.stopBtn.disabled = !running;
    this.els.saveJsonBtn.disabled = !firstDone || running;
    this.els.openPreviewBtn.disabled = !this.baseJsonPath;
    this.els.restoreBtn.disabled =
      !firstDone || running || this.selectedCheckpointIdx < 0;
  }

  async startFirstPass() {
    if (!this.imagePath) return;
    if (this.regionState) this.regionState.running = true;
    this.updateButtons();
    try {
      const res = await callApi("region_start_first_pass", {
        profile_label: this.els.profileSelect.value,
        total_budget: parseInt(this.els.totalBudget.value, 10) || 2000,
        first_layers: parseInt(this.els.firstLayers.value, 10) || 1000,
      });
      if (res && !res.ok) {
        if (this.regionState) this.regionState.running = false;
        this.updateButtons();
      }
    } catch (_) {
      if (this.regionState) this.regionState.running = false;
      this.updateButtons();
    }
  }

  async startRegionPass() {
    if (!this.regionState || !this.regionState.is_first_pass_done || !this.shapes.length) return;
    const workW = this.regionState.working_width || this.els.canvas.width;
    const workH = this.regionState.working_height || this.els.canvas.height;
    const scaleX = workW / Math.max(1, this.els.canvas.width);
    const scaleY = workH / Math.max(1, this.els.canvas.height);

    const mappedShapes = this.shapes.map((s) => ({
      tool: s.tool,
      coords: s.coords.map((v, idx) => (idx % 2 === 0 ? v * scaleX : v * scaleY)),
      rotation: s.rotation || 0,
      brush_size: (s.brush_size || 24) * scaleX,
      exclude: Boolean(s.exclude),
    }));

    this.regionState.running = true;
    this.updateButtons();
    try {
      const res = await callApi("region_start_pass", {
        region_layers: parseInt(this.els.regionLayers.value, 10) || 300,
        shapes: mappedShapes,
      });
      if (res && !res.ok) {
        this.regionState.running = false;
        this.updateButtons();
      }
    } catch (_) {
      this.regionState.running = false;
      this.updateButtons();
    }
  }

  async restoreCheckpoint() {
    if (this.selectedCheckpointIdx < 0) return;
    const res = await callApi("region_restore_checkpoint", this.selectedCheckpointIdx);
    if (res && res.ok) {
      if (res.preview_data_url) this.previewUrl = res.preview_data_url;
      if (res.heatmap_data_url) this.heatmapUrl = res.heatmap_data_url;
      if (res.state) this.applyRegionState(res.state);
      this.renderStage();
    }
  }

  openInGamePreview(options = {}) {
    if (!this.app.ingamePreview) return;
    if (this.viewMode === "original" && this.imagePath) {
      this.app.ingamePreview.open("image", this.imagePath, { forceImage: true, ...options });
    } else if (this.baseJsonPath) {
      this.app.ingamePreview.open("json", this.baseJsonPath, options);
    } else if (this.imagePath) {
      this.app.ingamePreview.open("image", this.imagePath, options);
    }
  }
}
