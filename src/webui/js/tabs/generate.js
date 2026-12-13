import { callApi, onEvent } from "../bridge.js";

function clampNum(v, lo, hi) {
  return Math.max(lo, Math.min(hi, v));
}

function parseFinite(raw, fallback) {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

export function computeAutoSubjectDetail(settings, maskCoverage = null) {
  const cfg = settings || {};
  const stopAt = clampNum(parseFinite(cfg.stopAt, 1800), 64, 3000);
  const perceptualWeight = clampNum(parseFinite(cfg.perceptualWeight, 0.45), 0, 2);
  const maxResolution = Math.round(parseFinite(cfg.maxResolution, 1800));
  const batchK = Math.round(parseFinite(cfg.batchK, 0));

  const layerT = clampNum((stopAt - 800) / (2950 - 800), 0, 1);
  let bg = 0.44 + 0.34 * layerT;

  const pwFactor = clampNum(perceptualWeight / 0.40, 0, 1);
  let fg = (1.90 - 0.25 * layerT) * (1 - pwFactor) + (2.15 - 0.50 * layerT) * pwFactor;

  if (maxResolution >= 2400) fg += 0.05;
  if (batchK === 1) fg += 0.05;

  if (maskCoverage !== null && maskCoverage !== undefined) {
    const covRaw = Number(maskCoverage);
    if (Number.isFinite(covRaw) && covRaw > 0 && covRaw < 1) {
      const cov = clampNum(covRaw, 0.01, 0.99);
      if (cov < 0.15) {
        const scale = (0.15 - cov) / 0.15;
        fg += 0.30 * scale;
        bg += 0.08 * scale;
      } else if (cov > 0.70) {
        const scale = (cov - 0.70) / 0.30;
        fg -= 0.25 * scale;
      }
    }
  }

  const fgOut = Math.round(clampNum(fg, 1.00, 3.50) * 100) / 100;
  const bgOut = Math.round(clampNum(bg, 0.20, 1.00) * 100) / 100;
  return { subject_detail: fgOut, bg_detail: bgOut };
}

export class GenerateTab {
  constructor(app) {
    this.app = app;
    this.selectedImagePath = null;
    this._baseProfileValues = null;
    this._saveAtManuallyEdited = false;
    this.subjectFocusEnabled = false;
    this.subjectDetailMode = "auto";
    this.subjectDetail = 2.00;
    this.bgDetail = 0.55;
    this.subjectMaskInfo = null;
    this._basePreviewDataUrl = null;
    this._maskReqSeq = 0;
    this.els = {
      addImagesBtn: document.getElementById("gen-add-images-btn"),
      dropzone: document.getElementById("gen-dropzone"),
      imageList: document.getElementById("gen-image-list"),
      profileSelect: document.getElementById("gen-profile-select"),
      profileDesc: document.getElementById("gen-profile-desc"),
      engineSeg: document.getElementById("gen-engine-seg"),
      gpuSelect: document.getElementById("gen-gpu-select"),
      gpuRefreshBtn: document.getElementById("gen-gpu-refresh-btn"),
      gpuHint: document.getElementById("gen-gpu-hint"),
      parallelSeg: document.getElementById("gen-parallel-seg"),
      importPresetBtn: document.getElementById("gen-import-preset-btn"),
      openPresetBtn: document.getElementById("gen-open-preset-btn"),
      customToggle: document.getElementById("gen-custom-toggle"),
      customBadge: document.getElementById("gen-custom-badge"),
      resetCustomBtn: document.getElementById("gen-reset-custom-btn"),
      presetSummary: document.getElementById("gen-preset-summary"),
      customBody: document.getElementById("gen-custom-body"),
      savePresetBtn: document.getElementById("gen-save-preset-btn"),
      stopAt: document.getElementById("custom-stop-at"),
      layersWarn: document.getElementById("custom-layers-warn"),
      maxRes: document.getElementById("custom-max-res"),
      randomSamples: document.getElementById("custom-random"),
      mutatedSamples: document.getElementById("custom-mutated"),
      saveAt: document.getElementById("custom-save-at"),
      preprocess: document.getElementById("custom-preprocess"),
      shapeMode: document.getElementById("custom-shape-mode"),
      batchK: document.getElementById("custom-batch-k"),
      perceptualWeight: document.getElementById("custom-perceptual-weight"),
      perceptualVal: document.getElementById("custom-perceptual-val"),
      enableGradients: document.getElementById("custom-enable-gradients"),
      enableSkew: document.getElementById("custom-enable-skew"),
      forceOpaque: document.getElementById("custom-force-opaque"),
      turboOnlyFields: Array.from(document.querySelectorAll("#tab-generate [data-turbo-only='true']")),
      subjectFocusToggle: document.getElementById("gen-subject-focus-toggle"),
      subjectBody: document.getElementById("gen-subject-body"),
      subjectModeBadge: document.getElementById("gen-subject-mode-badge"),
      subjectStatusPill: document.getElementById("gen-subject-status-pill"),
      subjectEditBtn: document.getElementById("gen-subject-edit-btn"),
      subjectRedetectBtn: document.getElementById("gen-subject-redetect-btn"),
      subjectOverlayToggle: document.getElementById("gen-subject-overlay-toggle"),
      subjectModeSeg: document.getElementById("gen-subject-mode-seg"),
      subjectDetailRange: document.getElementById("gen-subject-detail"),
      subjectDetailVal: document.getElementById("gen-subject-detail-val"),
      bgDetailRange: document.getElementById("gen-bg-detail"),
      bgDetailVal: document.getElementById("gen-bg-detail-val"),
      startBtn: document.getElementById("gen-start-btn"),
      stopBtn: document.getElementById("gen-stop-btn"),
      openOutputBtn: document.getElementById("gen-open-output-btn"),
      previewImg: document.getElementById("gen-preview-img"),
      previewEmpty: document.getElementById("gen-preview-empty"),
      previewName: document.getElementById("gen-preview-filename"),
      cropBtn: document.getElementById("gen-crop-btn"),
      openPreviewBtn: document.getElementById("gen-open-preview-btn"),
      expandPreviewBtn: document.getElementById("gen-expand-preview-btn"),
      saveModal: document.getElementById("save-preset-modal"),
      saveNameInput: document.getElementById("save-preset-name"),
      saveCancelBtn: document.getElementById("save-preset-cancel"),
      saveConfirmBtn: document.getElementById("save-preset-confirm"),
    };
    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;
    els.addImagesBtn.addEventListener("click", () => this.pickImages());
    els.dropzone.addEventListener("click", () => this.pickImages());
    els.dropzone.addEventListener("dragover", (e) => {
      e.preventDefault();
      els.dropzone.classList.add("drag-over");
    });
    els.dropzone.addEventListener("dragleave", () => els.dropzone.classList.remove("drag-over"));
    els.dropzone.addEventListener("drop", () => els.dropzone.classList.remove("drag-over"));

    els.profileSelect.addEventListener("change", () => this.syncProfileDescription());
    els.gpuSelect.addEventListener("change", async () => {
      this.app.state.selected_gpu_key = els.gpuSelect.value;
      await callApi("set_gpu_device", els.gpuSelect.value);
    });
    els.gpuRefreshBtn.addEventListener("click", () => callApi("refresh_gpu_devices"));
    els.importPresetBtn.addEventListener("click", () => this.importPreset());
    els.openPresetBtn.addEventListener("click", () => callApi("open_preset_folder"));

    els.customToggle.addEventListener("change", () => this.syncCustomState());
    if (els.resetCustomBtn) {
      els.resetCustomBtn.addEventListener("click", () => this.resetCustomToProfile());
    }
    els.stopAt.addEventListener("input", () => {
      this._syncSaveAtFromStopAt();
      this._validateLayersInput();
      this._updateCustomDiffUI();
      this._syncAutoSubjectDetail();
    });
    els.saveAt.addEventListener("input", () => {
      this._saveAtManuallyEdited = true;
      this._updateCustomDiffUI();
    });
    if (els.perceptualWeight) {
      els.perceptualWeight.addEventListener("input", () => {
        if (els.perceptualVal) {
          els.perceptualVal.textContent = Number(els.perceptualWeight.value || 0).toFixed(2);
        }
        this._updateCustomDiffUI();
        this._syncAutoSubjectDetail();
      });
    }
    for (const ctrl of [els.maxRes, els.randomSamples, els.mutatedSamples, els.preprocess, els.shapeMode, els.batchK, els.enableGradients, els.enableSkew, els.forceOpaque]) {
      if (!ctrl) continue;
      const evt = ctrl.tagName === "INPUT" && ctrl.type !== "checkbox" ? "input" : "change";
      ctrl.addEventListener(evt, () => {
        this._updateCustomDiffUI();
        this._syncAutoSubjectDetail();
      });
    }

    if (els.subjectFocusToggle) {
      els.subjectFocusToggle.addEventListener("change", () => {
        this.subjectFocusEnabled = els.subjectFocusToggle.checked;
        this._syncSubjectFocusUI();
        callApi("set_subject_focus_prefs", this.subjectFocusEnabled, this.subjectDetailMode);
        if (this.subjectFocusEnabled) {
          this._syncAutoSubjectDetail();
          if (this.selectedImagePath) {
            this._ensureSubjectMask(false);
          }
        } else {
          this._refreshSubjectPreview();
        }
      });
    }
    if (els.subjectOverlayToggle) {
      els.subjectOverlayToggle.addEventListener("change", () => this._refreshSubjectPreview());
    }
    if (els.subjectModeSeg) {
      els.subjectModeSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
        btn.addEventListener("click", () => {
          this.setSubjectDetailMode(btn.dataset.mode || "auto");
        });
      });
    }
    if (els.subjectDetailRange) {
      els.subjectDetailRange.addEventListener("input", () => this._onManualSubjectSliderInput());
    }
    if (els.bgDetailRange) {
      els.bgDetailRange.addEventListener("input", () => this._onManualSubjectSliderInput());
    }
    if (els.subjectEditBtn) {
      els.subjectEditBtn.addEventListener("click", () => this._openSubjectEditor());
    }
    if (els.subjectRedetectBtn) {
      els.subjectRedetectBtn.addEventListener("click", () => this._ensureSubjectMask(true));
    }

    els.savePresetBtn.addEventListener("click", () => {
      const baseName = (els.profileSelect.value || "custom").replace(/^\d+\.\s*/, "").replace(/\s*\/\s*/g, " - ");
      els.saveNameInput.value = "";
      els.saveNameInput.placeholder = `${baseName} (custom)`;
      els.saveModal.classList.add("open");
      els.saveNameInput.focus();
    });
    els.saveNameInput.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        this.confirmSavePreset();
      } else if (e.key === "Escape") {
        els.saveModal.classList.remove("open");
      }
    });
    els.saveCancelBtn.addEventListener("click", () => els.saveModal.classList.remove("open"));
    els.saveConfirmBtn.addEventListener("click", () => this.confirmSavePreset());

    els.startBtn.addEventListener("click", () => this.startGenerate());
    els.stopBtn.addEventListener("click", () => callApi("stop_generate"));
    els.openOutputBtn.addEventListener("click", () => callApi("open_output_folder"));
    if (els.openPreviewBtn) {
      els.openPreviewBtn.addEventListener("click", () => this.openInGamePreview());
    }
    if (els.cropBtn) {
      els.cropBtn.addEventListener("click", () => {
        if (this.selectedImagePath && this.app.cropModal) {
          this.app.cropModal.open("image", this.selectedImagePath);
        }
      });
    }
    if (els.expandPreviewBtn) {
      els.expandPreviewBtn.addEventListener("click", () => this.openInGamePreview({ fullscreen: true }));
    }
    if (els.previewImg) {
      els.previewImg.addEventListener("dblclick", () => this.openInGamePreview());
    }

    onEvent("images_updated", (data) => {
      this.app.state.images = data.images || [];
      if (data.json_files) this.app.syncJsonFiles(data.json_files);
      this.renderImages();
      if (data.added && data.added.length) {
        this.selectImage(data.added[0]);
      }
    });

    onEvent("gpu_devices_updated", (data) => {
      this.app.state.gpu_devices = data.gpu_devices || [];
      this.app.state.selected_gpu_key = data.selected_gpu_key || "";
      this.app.state.gpu_scan_done = Boolean(data.gpu_scan_done);
      this.renderGpuOptions();
    });

    onEvent("preview_updated", (data) => {
      if (data && data.ok && data.data_url) {
        this.showPreview(data.data_url, data.path);
      }
    });

    onEvent("status", (data) => {
      if (typeof data.generation_running === "boolean") {
        this.setRunningState(data.generation_running);
      }
    });
  }

  render() {
    this.subjectFocusEnabled = Boolean(this.app.state && this.app.state.subject_focus_enabled);
    this.subjectDetailMode =
      this.app.state && this.app.state.subject_detail_mode === "manual" ? "manual" : "auto";
    this.renderImages();
    this.renderProfiles();
    this.renderEngines();
    this.renderGpuOptions();
    this.renderParallelOptions();
    this._syncTurboOnlyFields();
    this.syncCustomState();
    this._syncSubjectFocusUI();
    this.setRunningState(Boolean(this.app.state.generation_running));
    if (this.app.state.images.length && !this.selectedImagePath) {
      this.selectImage(this.app.state.images[0].path);
    }
  }

  async pickImages() {
    const res = await callApi("pick_images");
    if (res) {
      this.app.state.images = res.images || [];
      if (res.json_files) this.app.syncJsonFiles(res.json_files);
      this.renderImages();
      if (res.added && res.added.length) {
        await this.selectImage(res.added[0]);
      }
    }
  }

  renderImages() {
    const { imageList } = this.els;
    const images = this.app.state.images || [];
    imageList.innerHTML = "";
    if (!images.length) {
      const empty = document.createElement("div");
      empty.className = "muted-text";
      empty.style.padding = "6px 8px";
      empty.textContent = this.app.tr("preview_hint");
      imageList.appendChild(empty);
      return;
    }
    for (const item of images) {
      const row = document.createElement("div");
      row.className = `queue-item${item.path === this.selectedImagePath ? " selected" : ""}`;
      const name = document.createElement("span");
      name.className = "queue-item-name";
      name.textContent = item.name;
      name.title = item.path;

      const rm = document.createElement("button");
      rm.className = "queue-remove";
      rm.type = "button";
      rm.textContent = "✕";
      rm.addEventListener("click", async (e) => {
        e.stopPropagation();
        const res = await callApi("remove_image", item.path);
        this.app.state.images = res.images || [];
        if (this.selectedImagePath === item.path) {
          this.selectedImagePath = null;
          this.subjectMaskInfo = null;
          this._basePreviewDataUrl = null;
          this.clearPreview();
          this._syncSubjectFocusUI();
        }
        this.renderImages();
      });

      row.addEventListener("click", () => this.selectImage(item.path));
      row.append(name, rm);
      imageList.appendChild(row);
    }
  }

  async selectImage(path) {
    this.selectedImagePath = path;
    this.subjectMaskInfo = null;
    this._basePreviewDataUrl = null;
    this.renderImages();
    this._syncSubjectFocusUI();
    const res = await callApi("get_preview", "image", path, false);
    if (res && res.ok && this.selectedImagePath === path) {
      this._basePreviewDataUrl = res.data_url;
      this._refreshSubjectPreview();
    }
    if (this.subjectFocusEnabled && this.app.state.selected_engine === "turbo") {
      await this._ensureSubjectMask(false);
    }
  }

  showPreview(dataUrl, path, { isSubjectOverlay = false } = {}) {
    const { previewImg, previewEmpty, previewName } = this.els;
    if (!isSubjectOverlay) {
      this._basePreviewDataUrl = dataUrl;
    }
    previewImg.src = dataUrl;
    previewImg.classList.add("visible");
    previewEmpty.style.display = "none";
    if (path) {
      const base = path.split(/[\\/]/).pop();
      previewName.textContent = base;
      previewName.style.display = "inline-flex";
    }
  }

  clearPreview() {
    const { previewImg, previewEmpty, previewName } = this.els;
    this._basePreviewDataUrl = null;
    previewImg.classList.remove("visible");
    previewImg.removeAttribute("src");
    previewEmpty.style.display = "block";
    previewName.style.display = "none";
  }

  openInGamePreview(options = {}) {
    if (!this.app.ingamePreview) return;
    if (this.selectedImagePath) {
      this.app.ingamePreview.open("image", this.selectedImagePath, options);
    } else {
      this.app.ingamePreview.openFilePicker();
    }
  }

  renderProfiles() {
    const { profileSelect } = this.els;
    const settings = this.app.state.settings || [];
    profileSelect.innerHTML = "";
    for (const item of settings) {
      const opt = document.createElement("option");
      opt.value = item.label;
      opt.textContent = item.label;
      profileSelect.appendChild(opt);
    }
    if (this.app.state.selected_profile_label) {
      profileSelect.value = this.app.state.selected_profile_label;
    }
    this.syncProfileDescription();
  }

  _currentProfile() {
    const label = this.els.profileSelect.value;
    return (this.app.state.settings || []).find((s) => s.label === label) || null;
  }

  _normalizedProfileValues(item) {
    const v = (item && item.values) || {};
    const stopAt = String(v.stopAt || "1800");
    return {
      stopAt,
      maxResolution: String(v.maxResolution || "1400"),
      randomSamples: String(v.randomSamples || "96000"),
      mutatedSamples: String(v.mutatedSamples || "4096"),
      saveAt: String(v.saveAt || stopAt),
      preprocessMode: String(v.preprocessMode || "none"),
      shapeMode: String(v.shapeMode || "dynamic"),
      batchK: String(v.batchK !== undefined ? v.batchK : "0"),
      perceptualWeight: Number(v.perceptualWeight || 0).toFixed(2),
      enableGradients: String(v.enableGradients !== undefined ? v.enableGradients : "true").toLowerCase() === "true" ? "true" : "false",
      enableSkew: String(v.enableSkew !== undefined ? v.enableSkew : "true").toLowerCase() === "true" ? "true" : "false",
      forceOpaqueShapes: String(v.forceOpaqueShapes || "false").toLowerCase() === "true" ? "true" : "false",
    };
  }

  _populateCustomFromProfile(item) {
    const norm = this._normalizedProfileValues(item);
    this._baseProfileValues = norm;
    this._saveAtManuallyEdited = false;

    this.els.stopAt.value = norm.stopAt;
    this.els.maxRes.value = norm.maxResolution;
    this.els.randomSamples.value = norm.randomSamples;
    this.els.mutatedSamples.value = norm.mutatedSamples;
    this.els.saveAt.value = norm.saveAt;
    this.els.preprocess.value = norm.preprocessMode;
    if (this.els.shapeMode) this.els.shapeMode.value = norm.shapeMode;
    if (this.els.batchK) this.els.batchK.value = norm.batchK;
    if (this.els.perceptualWeight) this.els.perceptualWeight.value = norm.perceptualWeight;
    if (this.els.perceptualVal) this.els.perceptualVal.textContent = norm.perceptualWeight;
    if (this.els.enableGradients) this.els.enableGradients.checked = norm.enableGradients === "true";
    if (this.els.enableSkew) this.els.enableSkew.checked = norm.enableSkew === "true";
    if (this.els.forceOpaque) this.els.forceOpaque.checked = norm.forceOpaqueShapes === "true";

    this._validateLayersInput();
    this._updatePresetSummary(norm);
    this._updateCustomDiffUI();
    this._syncAutoSubjectDetail();
  }

  _updatePresetSummary(norm) {
    if (!this.els.presetSummary || !norm) return;
    const isTurbo = this.app.state.selected_engine === "turbo";
    const kSamples = Number(norm.randomSamples || 0);
    const samplesText = kSamples >= 1000 ? `${Math.round(kSamples / 1000)}k` : String(kSamples);
    const parts = [
      `${norm.stopAt} L`,
      `${norm.maxResolution}px`,
      `${samplesText} samples`,
    ];
    if (isTurbo) {
      parts.push(norm.shapeMode);
      parts.push(norm.batchK === "0" ? "Batch K Auto" : `Batch K ${norm.batchK}`);
      if (Number(norm.perceptualWeight) > 0) {
        parts.push(`Edge ${norm.perceptualWeight}`);
      }
    }
    this.els.presetSummary.textContent = parts.join(" · ");
  }

  _syncSaveAtFromStopAt() {
    if (this._saveAtManuallyEdited || !this._baseProfileValues) return;
    const newStop = parseInt(this.els.stopAt.value, 10);
    if (!Number.isFinite(newStop) || newStop <= 0) return;
    const baseParts = String(this._baseProfileValues.saveAt || "")
      .split(",")
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => Number.isFinite(n) && n > 0 && n < newStop);
    baseParts.push(newStop);
    const deduped = Array.from(new Set(baseParts)).sort((a, b) => a - b);
    this.els.saveAt.value = deduped.join(",");
  }

  _validateLayersInput() {
    const val = parseInt(this.els.stopAt.value, 10);
    const overLimit = Number.isFinite(val) && val > 3000;
    const invalid = !Number.isFinite(val) || val <= 0;
    this.els.stopAt.classList.toggle("error", overLimit || invalid);
    if (this.els.layersWarn) {
      this.els.layersWarn.style.display = overLimit ? "block" : "none";
    }
  }

  _updateCustomDiffUI() {
    if (!this._baseProfileValues) return;
    const base = this._baseProfileValues;
    const isTurbo = this.app.state.selected_engine === "turbo";
    const checks = [
      [this.els.stopAt, this.els.stopAt.value.trim() !== base.stopAt],
      [this.els.maxRes, this.els.maxRes.value.trim() !== base.maxResolution],
      [this.els.randomSamples, this.els.randomSamples.value.trim() !== base.randomSamples],
      [this.els.mutatedSamples, this.els.mutatedSamples.value.trim() !== base.mutatedSamples],
      [this.els.saveAt, this.els.saveAt.value.trim() !== base.saveAt],
      [this.els.preprocess, this.els.preprocess.value !== base.preprocessMode],
      [this.els.forceOpaque, (this.els.forceOpaque && this.els.forceOpaque.checked ? "true" : "false") !== base.forceOpaqueShapes],
    ];
    if (isTurbo) {
      if (this.els.shapeMode) checks.push([this.els.shapeMode, this.els.shapeMode.value !== base.shapeMode]);
      if (this.els.batchK) checks.push([this.els.batchK, this.els.batchK.value !== base.batchK]);
      if (this.els.perceptualWeight) {
        checks.push([
          this.els.perceptualWeight,
          Math.abs(Number(this.els.perceptualWeight.value || 0) - Number(base.perceptualWeight || 0)) > 0.005,
        ]);
      }
      if (this.els.enableGradients) {
        checks.push([this.els.enableGradients, (this.els.enableGradients.checked ? "true" : "false") !== base.enableGradients]);
      }
      if (this.els.enableSkew) {
        checks.push([this.els.enableSkew, (this.els.enableSkew.checked ? "true" : "false") !== base.enableSkew]);
      }
    }

    let modCount = 0;
    for (const [el, changed] of checks) {
      if (!el) continue;
      const field = el.closest(".field");
      if (field) field.classList.toggle("is-modified", changed);
      if (changed) modCount += 1;
    }

    const enabled = this.els.customToggle.checked;
    if (this.els.customBadge) {
      this.els.customBadge.style.display = enabled && modCount > 0 ? "inline-flex" : "none";
      if (modCount > 0) {
        this.els.customBadge.textContent = this.app.tr("custom_modified_count").replace("{count}", String(modCount));
      }
    }
    if (this.els.resetCustomBtn) {
      this.els.resetCustomBtn.style.display = enabled ? "inline-flex" : "none";
      this.els.resetCustomBtn.disabled = modCount === 0;
    }
    if (this.els.savePresetBtn) {
      this.els.savePresetBtn.style.display = enabled ? "inline-flex" : "none";
    }
  }

  _syncTurboOnlyFields() {
    const isTurbo = this.app.state.selected_engine === "turbo";
    for (const field of this.els.turboOnlyFields || []) {
      field.style.display = isTurbo ? "" : "none";
    }
    if (this._baseProfileValues) {
      this._updatePresetSummary(this._baseProfileValues);
      this._updateCustomDiffUI();
    }
    this._syncSubjectFocusUI();
    if (isTurbo && this.subjectFocusEnabled && this.selectedImagePath && !this.subjectMaskInfo) {
      this._ensureSubjectMask(false);
    }
  }

  resetCustomToProfile() {
    const item = this._currentProfile();
    if (item) {
      this._populateCustomFromProfile(item);
    }
  }

  syncProfileDescription() {
    const label = this.els.profileSelect.value;
    this.app.state.selected_profile_label = label;
    const item = this._currentProfile();
    this.els.profileDesc.textContent = item ? item.description : "";
    if (item) {
      this._populateCustomFromProfile(item);
    }
  }

  renderEngines() {
    const { engineSeg } = this.els;
    engineSeg.innerHTML = "";
    for (const eng of this.app.state.engines || []) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `segmented-btn${eng.key === this.app.state.selected_engine ? " active" : ""}`;
      btn.textContent = eng.label;
      btn.disabled = !eng.available;
      btn.addEventListener("click", async () => {
        const res = await callApi("set_engine", eng.key);
        this.app.state.selected_engine = res.selected_engine;
        if (Array.isArray(res.settings)) {
          this.app.state.settings = res.settings;
          this.app.state.selected_profile_label = res.selected_profile_label || "";
          this.renderProfiles();
          if (this.app.regionTab) this.app.regionTab.renderProfiles();
        }
        this.renderEngines();
        this._syncTurboOnlyFields();
        this.app.updateEngineBadge();
      });
      engineSeg.appendChild(btn);
    }
  }

  renderGpuOptions() {
    const { gpuSelect, gpuHint } = this.els;
    const devices = this.app.state.gpu_devices || [];
    gpuSelect.innerHTML = "";
    const autoOpt = document.createElement("option");
    autoOpt.value = "";
    autoOpt.textContent = this.app.tr("gpu_device_auto");
    gpuSelect.appendChild(autoOpt);
    for (const dev of devices) {
      const opt = document.createElement("option");
      opt.value = dev.key;
      opt.textContent = dev.label;
      gpuSelect.appendChild(opt);
    }
    gpuSelect.value = this.app.state.selected_gpu_key || "";
    const empty = this.app.state.gpu_scan_done && !devices.length;
    gpuHint.textContent = this.app.tr(empty ? "gpu_device_none" : "gpu_device_hint");
  }

  renderParallelOptions() {
    const { parallelSeg } = this.els;
    const maxJobs = this.app.state.max_parallel_jobs || 4;
    parallelSeg.innerHTML = "";
    for (let n = 1; n <= maxJobs; n++) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `segmented-btn${n === this.app.state.parallel_jobs ? " active" : ""}`;
      btn.textContent = String(n);
      btn.addEventListener("click", async () => {
        const res = await callApi("set_parallel_jobs", n);
        this.app.state.parallel_jobs = res.parallel_jobs;
        this.renderParallelOptions();
      });
      parallelSeg.appendChild(btn);
    }
  }

  syncCustomState() {
    const enabled = this.els.customToggle.checked;
    this.els.customBody.classList.toggle("open", enabled);
    if (!enabled) {
      this.syncProfileDescription();
    } else {
      this._updateCustomDiffUI();
      this._syncAutoSubjectDetail();
    }
  }

  _currentEffectiveSettings() {
    if (this.els.customToggle && this.els.customToggle.checked) {
      return this._customValues();
    }
    return this._baseProfileValues || this._customValues();
  }

  setSubjectDetailMode(mode, { persist = true } = {}) {
    this.subjectDetailMode = mode === "manual" ? "manual" : "auto";
    if (persist) {
      callApi("set_subject_focus_prefs", this.subjectFocusEnabled, this.subjectDetailMode);
    }
    if (this.subjectDetailMode === "auto") {
      this._syncAutoSubjectDetail();
    }
    this._syncSubjectFocusUI();
  }

  _onManualSubjectSliderInput() {
    if (this.els.subjectDetailRange) {
      this.subjectDetail = Number(this.els.subjectDetailRange.value || 2.0);
    }
    if (this.els.bgDetailRange) {
      this.bgDetail = Number(this.els.bgDetailRange.value || 0.55);
    }
    if (this.subjectDetailMode !== "manual") {
      this.subjectDetailMode = "manual";
      callApi("set_subject_focus_prefs", this.subjectFocusEnabled, "manual");
    }
    this._syncSubjectFocusUI();
  }

  _syncAutoSubjectDetail() {
    if (this.subjectDetailMode !== "auto") return;
    const cov = this.subjectMaskInfo && typeof this.subjectMaskInfo.coverage === "number"
      ? this.subjectMaskInfo.coverage
      : null;
    const auto = computeAutoSubjectDetail(this._currentEffectiveSettings(), cov);
    this.subjectDetail = auto.subject_detail;
    this.bgDetail = auto.bg_detail;
    this._syncSubjectFocusUI();
  }

  _syncSubjectFocusUI() {
    const { els } = this;
    const isTurbo = this.app.state.selected_engine === "turbo";
    const active = isTurbo && this.subjectFocusEnabled;

    if (els.subjectFocusToggle) els.subjectFocusToggle.checked = this.subjectFocusEnabled;
    if (els.subjectBody) els.subjectBody.classList.toggle("open", active);
    if (els.subjectModeBadge) {
      els.subjectModeBadge.style.display = active ? "inline-flex" : "none";
      els.subjectModeBadge.textContent =
        this.subjectDetailMode === "manual"
          ? this.app.tr("subject_focus_mode_manual")
          : this.app.tr("subject_focus_mode_auto");
    }
    if (els.subjectModeSeg) {
      els.subjectModeSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
        btn.classList.toggle("active", btn.dataset.mode === this.subjectDetailMode);
      });
    }
    if (els.subjectDetailRange) els.subjectDetailRange.value = this.subjectDetail.toFixed(2);
    if (els.subjectDetailVal) els.subjectDetailVal.textContent = `${this.subjectDetail.toFixed(2)}x`;
    if (els.bgDetailRange) els.bgDetailRange.value = this.bgDetail.toFixed(2);
    if (els.bgDetailVal) els.bgDetailVal.textContent = `${this.bgDetail.toFixed(2)}x`;

    const hasImg = Boolean(this.selectedImagePath);
    if (els.subjectEditBtn) els.subjectEditBtn.disabled = !active || !hasImg;
    if (els.subjectRedetectBtn) els.subjectRedetectBtn.disabled = !active || !hasImg;
    if (els.subjectStatusPill) {
      if (!hasImg) {
        els.subjectStatusPill.textContent = this.app.tr("subject_focus_no_image");
      } else if (this.subjectMaskInfo && this.subjectMaskInfo.ok) {
        const pct = Math.round((this.subjectMaskInfo.coverage || 0) * 100);
        const tag = this.subjectMaskInfo.edited
          ? this.app.tr("subject_focus_edited")
          : (this.subjectMaskInfo.method === "onnx" ? "ONNX" : "CV");
        els.subjectStatusPill.textContent = `${tag} · ${pct}%`;
      } else {
        els.subjectStatusPill.textContent = this.app.tr("subject_focus_detecting");
      }
    }
  }

  _refreshSubjectPreview() {
    if (!this.selectedImagePath || this.app.state.generation_running) return;
    const isTurbo = this.app.state.selected_engine === "turbo";
    const showOverlay =
      isTurbo &&
      this.subjectFocusEnabled &&
      this.els.subjectOverlayToggle &&
      this.els.subjectOverlayToggle.checked &&
      this.subjectMaskInfo &&
      this.subjectMaskInfo.ok &&
      this.subjectMaskInfo.overlay_data_url;
    if (showOverlay) {
      this.showPreview(this.subjectMaskInfo.overlay_data_url, this.selectedImagePath, { isSubjectOverlay: true });
    } else if (this._basePreviewDataUrl) {
      this.showPreview(this._basePreviewDataUrl, this.selectedImagePath, { isSubjectOverlay: true });
    }
  }

  async _ensureSubjectMask(forceRedetect = false) {
    if (!this.selectedImagePath) return;
    const targetPath = this.selectedImagePath;
    const seq = ++this._maskReqSeq;
    if (this.els.subjectStatusPill) {
      this.els.subjectStatusPill.textContent = this.app.tr("subject_focus_detecting");
    }
    const res = await callApi("detect_subject_mask", targetPath, Boolean(forceRedetect));
    if (seq !== this._maskReqSeq || this.selectedImagePath !== targetPath) return;
    if (res && res.ok) {
      this.subjectMaskInfo = res;
      this._syncAutoSubjectDetail();
      this._syncSubjectFocusUI();
      this._refreshSubjectPreview();
    } else if (this.els.subjectStatusPill) {
      this.els.subjectStatusPill.textContent = (res && res.error) || "Detection failed";
    }
  }

  _openSubjectEditor() {
    if (!this.selectedImagePath || !this.app.subjectModal) return;
    const targetPath = this.selectedImagePath;
    this.app.subjectModal.open(targetPath, this.subjectMaskInfo, (savedRes) => {
      if (this.selectedImagePath === targetPath && savedRes && savedRes.ok) {
        this.subjectMaskInfo = savedRes;
        this._syncAutoSubjectDetail();
        this._syncSubjectFocusUI();
        this._refreshSubjectPreview();
      }
    });
  }

  async importPreset() {
    const res = await callApi("import_preset_file");
    if (res && res.ok) {
      this.app.state.settings = res.settings;
      this.app.state.selected_profile_label = res.selected_profile_label;
      this.renderProfiles();
      if (this.app.regionTab) this.app.regionTab.renderProfiles();
    }
  }

  async confirmSavePreset() {
    const name = this.els.saveNameInput.value.trim();
    const res = await callApi("save_custom_preset", name, this.els.profileSelect.value, this._customValues());
    if (res && res.ok) {
      this.app.state.settings = res.settings;
      this.app.state.selected_profile_label = res.selected_profile_label;
      this.renderProfiles();
      if (this.app.regionTab) this.app.regionTab.renderProfiles();
      this.els.saveModal.classList.remove("open");
    }
  }

  _customValues() {
    const vals = {
      stopAt: this.els.stopAt.value.trim(),
      maxResolution: this.els.maxRes.value.trim(),
      randomSamples: this.els.randomSamples.value.trim(),
      mutatedSamples: this.els.mutatedSamples.value.trim(),
      saveAt: this.els.saveAt.value.trim(),
      preprocessMode: this.els.preprocess.value,
      forceOpaqueShapes: this.els.forceOpaque && this.els.forceOpaque.checked ? "true" : "false",
    };
    if (this.app.state.selected_engine === "turbo") {
      if (this.els.shapeMode) vals.shapeMode = this.els.shapeMode.value;
      if (this.els.batchK) vals.batchK = this.els.batchK.value;
      if (this.els.perceptualWeight) {
        vals.perceptualWeight = Number(this.els.perceptualWeight.value || 0).toFixed(2);
      }
      if (this.els.enableGradients) vals.enableGradients = this.els.enableGradients.checked ? "true" : "false";
      if (this.els.enableSkew) vals.enableSkew = this.els.enableSkew.checked ? "true" : "false";
    }
    return vals;
  }

  async startGenerate() {
    const isTurbo = this.app.state.selected_engine === "turbo";
    const res = await callApi("start_generate", {
      profile_label: this.els.profileSelect.value,
      use_custom: this.els.customToggle.checked,
      custom_values: this._customValues(),
      subject_focus: {
        enabled: isTurbo && this.subjectFocusEnabled,
        mode: this.subjectDetailMode,
        subject_detail: this.subjectDetail,
        bg_detail: this.bgDetail,
      },
    });
    if (res && res.ok) {
      this.setRunningState(true);
    }
  }

  setRunningState(running) {
    this.app.state.generation_running = running;
    this.els.startBtn.disabled = running;
    this.els.stopBtn.disabled = !running;
  }
}
