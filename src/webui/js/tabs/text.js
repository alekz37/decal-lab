import { callApi, onEvent } from "../bridge.js";

export class TextTab {
  constructor(app) {
    this.app = app;
    this.bootstrap = null;
    this.mode = "typed"; // typed | trace
    this.activeScript = "universal";
    this.selectedFontPath = {};
    this.recommendedFont = null;
    this.selectedJsonPath = null;
    this.referenceImagePath = "";
    this.color = { r: 255, g: 255, b: 255, a: 255, hex: "#ffffff", forza: [0, 0, 1] };
    this._timerEstimate = null;
    this._timerPreview = null;
    this._charLibId = "latin_extended";
    this._charLibPage = 0;
    this._charLibTotalPages = 1;

    this.els = {
      shapeNotice: document.getElementById("txt-shape-notice"),
      dismissNoticeBtn: document.getElementById("txt-dismiss-notice-btn"),
      showNoticeBtn: document.getElementById("txt-show-notice-btn"),
      modeSeg: document.getElementById("txt-mode-seg"),
      typedPanel: document.getElementById("txt-typed-panel"),
      tracePanel: document.getElementById("txt-trace-panel"),
      scriptSeg: document.getElementById("txt-script-seg"),
      scriptHint: document.getElementById("txt-script-hint"),
      input: document.getElementById("txt-input"),
      clearBtn: document.getElementById("txt-clear-btn"),
      charLibBtn: document.getElementById("txt-char-lib-btn"),
      benchmarkBtn: document.getElementById("txt-benchmark-btn"),
      coverageRow: document.getElementById("txt-coverage-row"),
      coverageText: document.getElementById("txt-coverage-text"),
      applyRecBtn: document.getElementById("txt-apply-rec-btn"),
      fontSearch: document.getElementById("txt-font-search"),
      fontSelect: document.getElementById("txt-font-select"),
      browseFontBtn: document.getElementById("txt-browse-font-btn"),
      refreshFontsBtn: document.getElementById("txt-refresh-fonts-btn"),
      fontSettingsBtn: document.getElementById("txt-font-settings-btn"),
      fontPreviewImg: document.getElementById("txt-font-preview-img"),
      fontPreviewEmpty: document.getElementById("txt-font-preview-empty"),
      pickRefBtn: document.getElementById("txt-pick-ref-btn"),
      refName: document.getElementById("txt-ref-name"),
      invertToggle: document.getElementById("txt-invert-toggle"),
      advancedToggle: document.getElementById("txt-advanced-toggle"),
      advancedBody: document.getElementById("txt-advanced-body"),
      presetSelect: document.getElementById("txt-preset-select"),
      fontSizeInput: document.getElementById("txt-font-size"),
      traceMethodSelect: document.getElementById("txt-trace-method"),
      shapeModeSelect: document.getElementById("txt-shape-mode"),
      cellSizeInput: document.getElementById("txt-cell-size"),
      maxLayersInput: document.getElementById("txt-max-layers"),
      fitBudgetToggle: document.getElementById("txt-fit-budget"),
      extraShapesToggle: document.getElementById("txt-extra-shapes"),
      boundaryMasksToggle: document.getElementById("txt-boundary-masks"),
      polishMasksToggle: document.getElementById("txt-polish-masks"),
      estimateReadout: document.getElementById("txt-estimate-readout"),
      colorDot: document.getElementById("txt-color-dot"),
      forzaReadout: document.getElementById("txt-forza-readout"),
      colorToggle: document.getElementById("txt-color-toggle"),
      colorBody: document.getElementById("txt-color-body"),
      colorPicker: document.getElementById("txt-color-picker"),
      colorHex: document.getElementById("txt-color-hex"),
      colorR: document.getElementById("txt-color-r"),
      colorG: document.getElementById("txt-color-g"),
      colorB: document.getElementById("txt-color-b"),
      colorA: document.getElementById("txt-color-a"),
      savedSwatches: document.getElementById("txt-saved-swatches"),
      saveColorBtn: document.getElementById("txt-save-color-btn"),
      generateBtn: document.getElementById("txt-generate-btn"),
      openFolderBtn: document.getElementById("txt-open-folder-btn"),
      previewTitle: document.getElementById("txt-preview-title"),
      previewFilename: document.getElementById("txt-preview-filename"),
      cropBtn: document.getElementById("txt-crop-btn"),
      openPreviewBtn: document.getElementById("txt-open-preview-btn"),
      expandPreviewBtn: document.getElementById("txt-expand-preview-btn"),
      previewImg: document.getElementById("txt-preview-img"),
      previewEmpty: document.getElementById("txt-preview-empty"),
      layerStack: document.getElementById("txt-layer-stack"),
      addJsonBtn: document.getElementById("txt-add-json-btn"),
      sendImportBtn: document.getElementById("txt-send-import-btn"),
      jsonList: document.getElementById("txt-json-list"),
      charModal: document.getElementById("char-library-modal"),
      charLibCloseBtn: document.getElementById("char-lib-close-btn"),
      charLibTabs: document.getElementById("char-lib-tabs"),
      charLibSearch: document.getElementById("char-lib-search"),
      charLibPrevBtn: document.getElementById("char-lib-prev-btn"),
      charLibNextBtn: document.getElementById("char-lib-next-btn"),
      charLibPage: document.getElementById("char-lib-page"),
      charLibGrid: document.getElementById("char-lib-grid"),
    };

    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;

    els.dismissNoticeBtn.addEventListener("click", () => {
      els.shapeNotice.style.display = "none";
      els.showNoticeBtn.style.display = "inline-flex";
    });
    els.showNoticeBtn.addEventListener("click", () => {
      els.shapeNotice.style.display = "flex";
      els.showNoticeBtn.style.display = "none";
    });

    els.modeSeg.querySelectorAll(".segmented-btn").forEach((btn) => {
      btn.addEventListener("click", () => this.setMode(btn.dataset.mode || "typed"));
    });

    els.input.addEventListener("input", () => this._onTextOrOptionChanged(true));
    els.clearBtn.addEventListener("click", () => {
      els.input.value = "";
      this._onTextOrOptionChanged(true);
    });
    els.benchmarkBtn.addEventListener("click", async () => {
      const res = await callApi("text_random_benchmark", this.activeScript);
      if (res && res.text) {
        els.input.value = res.text;
        this._onTextOrOptionChanged(true);
      }
    });

    els.fontSearch.addEventListener("input", () => this.renderFontDropdown());
    els.fontSelect.addEventListener("change", () => {
      this.selectedFontPath[this.activeScript] = els.fontSelect.value;
      this._onTextOrOptionChanged(true);
    });
    els.browseFontBtn.addEventListener("click", async () => {
      const res = await callApi("text_browse_font");
      if (res && res.ok) {
        const list = (this.bootstrap.fonts_by_script[this.activeScript] ||= []);
        if (!list.some((f) => f.path === res.path)) {
          list.unshift({ label: res.label, path: res.path });
        }
        this.selectedFontPath[this.activeScript] = res.path;
        this.renderFontDropdown();
        this._onTextOrOptionChanged(true);
      }
    });
    els.refreshFontsBtn.addEventListener("click", async () => {
      els.refreshFontsBtn.disabled = true;
      try {
        await callApi("text_discover_fonts", this.activeScript, true);
      } catch (_) {
        els.refreshFontsBtn.disabled = false;
      }
    });
    els.fontSettingsBtn.addEventListener("click", () => callApi("text_open_font_settings"));
    els.applyRecBtn.addEventListener("click", () => {
      if (!this.recommendedFont || !this.recommendedFont.path) return;
      const list = (this.bootstrap.fonts_by_script[this.activeScript] ||= []);
      if (!list.some((f) => f.path === this.recommendedFont.path)) {
        list.unshift({ label: this.recommendedFont.label, path: this.recommendedFont.path });
      }
      this.selectedFontPath[this.activeScript] = this.recommendedFont.path;
      this.renderFontDropdown();
      this._onTextOrOptionChanged(true);
    });

    els.pickRefBtn.addEventListener("click", async () => {
      const res = await callApi("text_pick_reference_image");
      if (res && res.ok) {
        this.referenceImagePath = res.path;
        els.refName.textContent = res.name;
        if (res.data_url) {
          els.previewImg.src = res.data_url;
          els.previewImg.classList.add("visible");
          els.previewEmpty.style.display = "none";
          els.previewFilename.textContent = res.name;
          els.previewFilename.style.display = "inline-flex";
        }
      }
    });

    els.advancedToggle.addEventListener("change", () => {
      els.advancedBody.classList.toggle("open", els.advancedToggle.checked);
    });
    els.colorToggle.addEventListener("change", () => {
      els.colorBody.classList.toggle("open", els.colorToggle.checked);
    });

    els.presetSelect.addEventListener("change", () => this.applyPreset(els.presetSelect.value));
    [
      els.fontSizeInput,
      els.traceMethodSelect,
      els.shapeModeSelect,
      els.cellSizeInput,
      els.maxLayersInput,
      els.fitBudgetToggle,
      els.extraShapesToggle,
      els.boundaryMasksToggle,
      els.polishMasksToggle,
    ].forEach((el) => {
      el.addEventListener("change", () => this._onTextOrOptionChanged(false));
    });

    els.colorPicker.addEventListener("input", () => this._applyHex(els.colorPicker.value));
    els.colorHex.addEventListener("change", () => this._applyHex(els.colorHex.value));
    [els.colorR, els.colorG, els.colorB, els.colorA].forEach((el) => {
      el.addEventListener("change", () => this._syncRgbInputs());
    });
    els.saveColorBtn.addEventListener("click", async () => {
      const res = await callApi("text_save_color", this.color.r, this.color.g, this.color.b, this.color.a);
      if (res && res.ok) {
        this.renderSwatches(res.saved_colors || []);
      }
    });

    els.generateBtn.addEventListener("click", () => this.startGenerate());
    els.openFolderBtn.addEventListener("click", () => callApi("text_open_output_folder"));
    els.addJsonBtn.addEventListener("click", async () => {
      const res = await callApi("text_add_json");
      if (res && res.json_files) {
        this.bootstrap.json_files = res.json_files;
        this.renderJsonList();
        if (res.added && res.added.length) {
          this.selectJson(res.added[res.added.length - 1]);
        }
      }
    });
    els.sendImportBtn.addEventListener("click", () => this.sendToImport());
    els.openPreviewBtn.addEventListener("click", () => {
      if (this.selectedJsonPath && this.app.ingamePreview) {
        this.app.ingamePreview.open("json", this.selectedJsonPath);
      }
    });
    if (els.cropBtn) {
      els.cropBtn.addEventListener("click", () => {
        if (this.selectedJsonPath && this.app.cropModal) {
          this.app.cropModal.open("json", this.selectedJsonPath);
        }
      });
    }
    if (els.expandPreviewBtn) {
      els.expandPreviewBtn.addEventListener("click", () => {
        if (this.selectedJsonPath && this.app.ingamePreview) {
          this.app.ingamePreview.open("json", this.selectedJsonPath, { fullscreen: true });
        }
      });
    }

    // Character Library Modal
    els.charLibBtn.addEventListener("click", () => this.openCharLibrary());
    els.charLibCloseBtn.addEventListener("click", () => els.charModal.classList.remove("open"));
    els.charLibSearch.addEventListener("input", () => {
      this._charLibPage = 0;
      this.loadCharLibraryPage();
    });
    els.charLibPrevBtn.addEventListener("click", () => {
      if (this._charLibPage > 0) {
        this._charLibPage--;
        this.loadCharLibraryPage();
      }
    });
    els.charLibNextBtn.addEventListener("click", () => {
      if (this._charLibPage + 1 < this._charLibTotalPages) {
        this._charLibPage++;
        this.loadCharLibraryPage();
      }
    });

    onEvent("text_fonts_ready", (data) => {
      els.refreshFontsBtn.disabled = false;
      if (data && data.ok && data.script && this.bootstrap) {
        this.bootstrap.fonts_by_script[data.script] = data.fonts || [];
        if (data.script === this.activeScript) {
          this.renderFontDropdown();
        }
      }
    });

    onEvent("text_json_done", (data) => {
      els.generateBtn.disabled = false;
      if (!data || !data.ok) return;
      if (this.bootstrap && data.json_files) {
        this.bootstrap.json_files = data.json_files;
      }
      this.selectedJsonPath = data.path;
      this.renderJsonList();
      if (data.preview_data_url) {
        els.previewImg.src = data.preview_data_url;
        els.previewImg.classList.add("visible");
        els.previewEmpty.style.display = "none";
      }
      els.previewFilename.textContent = data.name;
      els.previewFilename.style.display = "inline-flex";
      els.openPreviewBtn.disabled = false;
      if (els.cropBtn) els.cropBtn.disabled = false;
      this._renderStackSummary(data.summary);
    });
  }

  async init() {
    this.bootstrap = await callApi("text_get_bootstrap");
    this.render();
  }

  render() {
    if (!this.bootstrap) return;
    this.renderScripts();
    this.renderOptionsDropdowns();
    this.renderFontDropdown();
    this.renderSwatches(this.bootstrap.saved_colors || []);
    if (this.bootstrap.last_color) {
      this._setColorObj(this.bootstrap.last_color);
    }
    this.renderJsonList();
    this.renderCharLibraryTabs();
  }

  setMode(mode) {
    this.mode = mode;
    this.els.modeSeg.querySelectorAll(".segmented-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    this.els.typedPanel.style.display = mode === "typed" ? "flex" : "none";
    this.els.tracePanel.style.display = mode === "trace" ? "flex" : "none";
    this.els.generateBtn.textContent =
      mode === "typed"
        ? this.app.tr("text_generate_typed")
        : this.app.tr("text_trace_image");
  }

  renderScripts() {
    const { scriptSeg } = this.els;
    scriptSeg.innerHTML = "";
    for (const s of this.bootstrap.scripts || []) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `segmented-btn${s.id === this.activeScript ? " active" : ""}`;
      btn.textContent = this.app.tr(s.label_key);
      btn.addEventListener("click", () => {
        this.activeScript = s.id;
        this.renderScripts();
        this.renderFontDropdown();
        this._maybeAutoCjkPreset(s.id);
        this._onTextOrOptionChanged(true);
      });
      scriptSeg.appendChild(btn);
    }
    const active = (this.bootstrap.scripts || []).find((s) => s.id === this.activeScript);
    this.els.scriptHint.textContent = active ? this.app.tr(active.hint_key) : "";
  }

  _maybeAutoCjkPreset(script) {
    if (script !== "universal" && this.els.presetSelect.value === "custom") {
      this.els.presetSelect.value = "efficient_cjk";
      this.applyPreset("efficient_cjk");
    }
  }

  renderOptionsDropdowns() {
    const { presetSelect, traceMethodSelect, shapeModeSelect } = this.els;
    presetSelect.innerHTML = "";
    for (const p of this.bootstrap.presets || []) {
      const opt = document.createElement("option");
      opt.value = p.id;
      opt.textContent = this.app.tr(p.label_key);
      presetSelect.appendChild(opt);
    }
    traceMethodSelect.innerHTML = "";
    for (const m of this.bootstrap.trace_methods || []) {
      const opt = document.createElement("option");
      opt.value = m.id;
      opt.textContent = this.app.tr(m.label_key);
      traceMethodSelect.appendChild(opt);
    }
    shapeModeSelect.innerHTML = "";
    for (const sm of this.bootstrap.shape_modes || []) {
      const opt = document.createElement("option");
      opt.value = sm.id;
      opt.textContent = this.app.tr(sm.label_key);
      shapeModeSelect.appendChild(opt);
    }
    this.els.maxLayersInput.value = String(this.bootstrap.default_max_drawable_layers || 1800);
  }

  applyPreset(presetId) {
    const preset = (this.bootstrap.presets || []).find((p) => p.id === presetId);
    if (!preset || presetId === "custom") return;
    this.els.shapeModeSelect.value = preset.shape_mode;
    this.els.cellSizeInput.value = String(preset.cell_size);
    this.els.fitBudgetToggle.checked = Boolean(preset.fit_layer_budget);
    this.els.extraShapesToggle.checked = Boolean(preset.extra_shapes);
    this.els.maxLayersInput.value = String(preset.max_drawable_layers || 1800);
    this._onTextOrOptionChanged(false);
  }

  renderFontDropdown() {
    const { fontSelect, fontSearch } = this.els;
    const query = (fontSearch.value || "").trim().toLowerCase();
    const allFonts = (this.bootstrap && this.bootstrap.fonts_by_script[this.activeScript]) || [];
    const filtered = query
      ? allFonts.filter((f) => f.label.toLowerCase().includes(query))
      : allFonts;

    fontSelect.innerHTML = "";
    for (const f of filtered) {
      const opt = document.createElement("option");
      opt.value = f.path;
      opt.textContent = f.label;
      fontSelect.appendChild(opt);
    }
    const desired = this.selectedFontPath[this.activeScript];
    if (desired && filtered.some((f) => f.path === desired)) {
      fontSelect.value = desired;
    } else if (filtered.length) {
      fontSelect.value = filtered[0].path;
      this.selectedFontPath[this.activeScript] = filtered[0].path;
    }
  }

  _onTextOrOptionChanged(checkPreviewAndCoverage) {
    clearTimeout(this._timerEstimate);
    this._timerEstimate = setTimeout(() => this._refreshEstimate(), 420);

    if (checkPreviewAndCoverage) {
      clearTimeout(this._timerPreview);
      this._timerPreview = setTimeout(() => {
        this._refreshCoverage();
        this._refreshFontPreview();
      }, 280);
    }
  }

  async _refreshCoverage() {
    const seq = (this._coverageReqId = (this._coverageReqId || 0) + 1);
    const text = this.els.input.value.trim();
    if (!text) {
      this.els.coverageRow.style.display = "none";
      return;
    }
    const res = await callApi(
      "text_check_coverage",
      text,
      this.els.fontSelect.value || "",
      this.activeScript
    );
    if (seq !== this._coverageReqId) return;
    if (!res || res.empty) {
      this.els.coverageRow.style.display = "none";
      return;
    }
    this.els.coverageRow.style.display = "flex";
    this.els.coverageRow.className = `txt-coverage-row ${res.ok ? "ok" : "error"}`;
    this.els.coverageText.textContent = res.message || "";
    if (res.recommended_path && res.recommended_path !== this.els.fontSelect.value) {
      this.recommendedFont = { path: res.recommended_path, label: res.recommended_label };
      this.els.applyRecBtn.style.display = "inline-flex";
    } else {
      this.recommendedFont = null;
      this.els.applyRecBtn.style.display = "none";
    }
  }

  async _refreshFontPreview() {
    const seq = (this._fontPreviewReqId = (this._fontPreviewReqId || 0) + 1);
    const text = this.els.input.value.trim();
    if (!text) {
      this.els.fontPreviewImg.classList.remove("visible");
      this.els.fontPreviewEmpty.style.display = "block";
      return;
    }
    const res = await callApi(
      "text_render_font_preview",
      text,
      this.els.fontSelect.value || "",
      44,
      [this.color.r, this.color.g, this.color.b, this.color.a],
      this.activeScript
    );
    if (seq !== this._fontPreviewReqId) return;
    if (res && res.ok && res.data_url) {
      this.els.fontPreviewImg.src = res.data_url;
      this.els.fontPreviewImg.classList.add("visible");
      this.els.fontPreviewEmpty.style.display = "none";
    }
  }

  _collectOptionsPayload() {
    return {
      text: this.els.input.value,
      script: this.activeScript,
      font_path: this.els.fontSelect.value || "",
      font_size: parseInt(this.els.fontSizeInput.value, 10) || 120,
      cell_size: parseInt(this.els.cellSizeInput.value, 10) || 1,
      shape_mode: this.els.shapeModeSelect.value || "rectangles",
      trace_method: this.els.traceMethodSelect.value || "grid",
      max_drawable_layers: parseInt(this.els.maxLayersInput.value, 10) || 1800,
      fit_layer_budget: this.els.fitBudgetToggle.checked,
      extra_shapes: this.els.extraShapesToggle.checked,
      include_boundary_masks: this.els.boundaryMasksToggle.checked,
      include_polish_masks: this.els.polishMasksToggle.checked,
      color: [this.color.r, this.color.g, this.color.b, this.color.a],
    };
  }

  async _refreshEstimate() {
    const seq = (this._estimateReqId = (this._estimateReqId || 0) + 1);
    const payload = this._collectOptionsPayload();
    if (!payload.text.trim()) {
      this.els.estimateReadout.textContent = this.app.tr("text_layer_estimate_idle");
      return;
    }
    const res = await callApi("text_estimate_layers", payload);
    if (seq !== this._estimateReqId) return;
    if (res && res.message) {
      this.els.estimateReadout.textContent = res.message;
    }
  }

  async _applyHex(hexStr) {
    const res = await callApi("text_describe_hex", hexStr, this.color.a);
    if (res && res.ok && res.color) {
      this._setColorObj(res.color);
      this._refreshFontPreview();
    }
  }

  _syncRgbInputs() {
    const clamp = (v) => Math.max(0, Math.min(255, parseInt(v, 10) || 0));
    this.color.r = clamp(this.els.colorR.value);
    this.color.g = clamp(this.els.colorG.value);
    this.color.b = clamp(this.els.colorB.value);
    this.color.a = clamp(this.els.colorA.value);
    const toHex = (n) => n.toString(16).padStart(2, "0");
    const hex = `#${toHex(this.color.r)}${toHex(this.color.g)}${toHex(this.color.b)}`;
    this._applyHex(hex);
  }

  _setColorObj(c) {
    this.color = { ...c };
    this.els.colorPicker.value = c.hex;
    this.els.colorHex.value = c.hex;
    this.els.colorR.value = String(c.r);
    this.els.colorG.value = String(c.g);
    this.els.colorB.value = String(c.b);
    this.els.colorA.value = String(c.a);
    this.els.colorDot.style.background = `rgba(${c.r}, ${c.g}, ${c.b}, ${(c.a / 255).toFixed(2)})`;
    if (c.forza) {
      this.els.forzaReadout.textContent = `FH H/S/B: ${c.forza[0]} / ${c.forza[1]} / ${c.forza[2]}`;
    }
  }

  renderSwatches(colors) {
    const wrap = this.els.savedSwatches;
    wrap.innerHTML = "";
    for (const c of colors) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "txt-swatch-btn";
      btn.style.background = `rgba(${c.r}, ${c.g}, ${c.b}, ${(c.a / 255).toFixed(2)})`;
      btn.title = `${c.hex} (A:${c.a})`;
      btn.addEventListener("click", () => {
        this._setColorObj(c);
        this._refreshFontPreview();
      });
      wrap.appendChild(btn);
    }
  }

  async startGenerate() {
    this.els.generateBtn.disabled = true;
    try {
      if (this.mode === "typed") {
        const res = await callApi("text_generate_typed", this._collectOptionsPayload());
        if (res && !res.ok) this.els.generateBtn.disabled = false;
      } else {
        const payload = {
          ...this._collectOptionsPayload(),
          image_path: this.referenceImagePath,
          invert: this.els.invertToggle.checked,
        };
        const res = await callApi("text_generate_trace", payload);
        if (res && !res.ok) this.els.generateBtn.disabled = false;
      }
    } catch (_) {
      this.els.generateBtn.disabled = false;
    }
  }

  renderJsonList() {
    const list = this.els.jsonList;
    const files = (this.bootstrap && this.bootstrap.json_files) || [];
    list.innerHTML = "";
    if (!files.length) {
      const empty = document.createElement("div");
      empty.className = "muted-text";
      empty.style.padding = "6px 8px";
      empty.textContent = this.app.tr("preview_hint");
      list.appendChild(empty);
      return;
    }

    for (const item of files) {
      const row = document.createElement("div");
      row.className = `queue-item${item.path === this.selectedJsonPath ? " selected" : ""}`;
      const name = document.createElement("span");
      name.className = "queue-item-name";
      name.textContent = item.name;
      name.title = item.path;

      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "queue-remove";
      rm.textContent = "✕";
      rm.addEventListener("click", async (e) => {
        e.stopPropagation();
        const res = await callApi("text_remove_json", item.path);
        this.bootstrap.json_files = res.json_files || [];
        if (this.selectedJsonPath === item.path) {
          this.selectedJsonPath = null;
          this.els.previewImg.classList.remove("visible");
          this.els.previewEmpty.style.display = "block";
          this.els.openPreviewBtn.disabled = true;
          if (this.els.cropBtn) this.els.cropBtn.disabled = true;
          this.els.layerStack.style.display = "none";
        }
        this.renderJsonList();
      });

      row.addEventListener("click", () => this.selectJson(item.path));
      row.append(name, rm);
      list.appendChild(row);
    }
  }

  async selectJson(path) {
    this.selectedJsonPath = path;
    this.renderJsonList();
    const seq = (this._selectJsonReqId = (this._selectJsonReqId || 0) + 1);
    const res = await callApi("get_preview", "json", path, false);
    if (seq !== this._selectJsonReqId || this.selectedJsonPath !== path) return;
    if (res && res.ok) {
      this.els.previewImg.src = res.data_url;
      this.els.previewImg.classList.add("visible");
      this.els.previewEmpty.style.display = "none";
      this.els.previewFilename.textContent = path.split(/[\\/]/).pop();
      this.els.previewFilename.style.display = "inline-flex";
      this.els.openPreviewBtn.disabled = false;
      if (this.els.cropBtn) this.els.cropBtn.disabled = false;
    }
    const stackRes = await callApi("text_layer_stack_summary", path);
    if (seq !== this._selectJsonReqId || this.selectedJsonPath !== path) return;
    if (stackRes && stackRes.ok) {
      this._renderStackSummary(stackRes.summary);
    }
  }

  _renderStackSummary(summary) {
    if (!summary) {
      this.els.layerStack.style.display = "none";
      return;
    }
    const d = summary.drawable_count || 0;
    const p = summary.polish_mask_count || 0;
    const b = summary.boundary_mask_count || 0;
    const t = summary.total_layers || 0;
    this.els.layerStack.textContent =
      p || b
        ? this.app
            .tr("text_layer_stack_summary")
            .replace("{drawable}", d)
            .replace("{polish}", p)
            .replace("{boundary}", b)
            .replace("{total}", t)
        : this.app
            .tr("text_layer_stack_no_masks")
            .replace("{drawable}", d)
            .replace("{total}", t);
    this.els.layerStack.style.display = "block";
  }

  async sendToImport() {
    const targets = this.selectedJsonPath ? [this.selectedJsonPath] : [];
    const res = await callApi("text_send_to_import", targets);
    if (res && res.ok) {
      this.app.syncJsonFiles(res.json_files || []);
      this.app.switchTab("import");
      if (this.app.importTab && res.added && res.added.length) {
        this.app.importTab.selectJson(res.added[0]);
      }
    }
  }

  renderCharLibraryTabs() {
    const wrap = this.els.charLibTabs;
    wrap.innerHTML = "";
    const labels = {
      latin_extended: "Latin+",
      hiragana: "Hiragana",
      katakana: "Katakana",
      kanji: "Kanji",
      hangul: "Hangul",
      hanzi: "Hanzi",
    };
    for (const id of (this.bootstrap && this.bootstrap.char_libraries) || []) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `segmented-btn${id === this._charLibId ? " active" : ""}`;
      btn.textContent = labels[id] || id;
      btn.addEventListener("click", () => {
        this._charLibId = id;
        this._charLibPage = 0;
        this.renderCharLibraryTabs();
        this.loadCharLibraryPage();
      });
      wrap.appendChild(btn);
    }
  }

  openCharLibrary() {
    this.els.charModal.classList.add("open");
    this.loadCharLibraryPage();
  }

  async loadCharLibraryPage() {
    const seq = (this._charLibReqId = (this._charLibReqId || 0) + 1);
    const res = await callApi(
      "text_get_char_library",
      this._charLibId,
      this._charLibPage,
      this.els.charLibSearch.value || ""
    );
    if (seq !== this._charLibReqId) return;
    if (!res || !res.ok) return;
    this._charLibPage = res.page;
    this._charLibTotalPages = res.total_pages;
    this.els.charLibPage.textContent = `${res.page + 1} / ${res.total_pages}`;
    const grid = this.els.charLibGrid;
    grid.innerHTML = "";
    for (const ch of res.chars || []) {
      const cell = document.createElement("button");
      cell.type = "button";
      cell.className = "char-lib-cell";
      cell.textContent = ch;
      cell.addEventListener("click", () => {
        const inp = this.els.input;
        const start = inp.selectionStart ?? inp.value.length;
        const end = inp.selectionEnd ?? inp.value.length;
        inp.value = inp.value.slice(0, start) + ch + inp.value.slice(end);
        inp.focus();
        inp.setSelectionRange(start + ch.length, start + ch.length);
        this._onTextOrOptionChanged(true);
      });
      grid.appendChild(cell);
    }
  }
}
