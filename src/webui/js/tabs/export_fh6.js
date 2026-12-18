import { callApi, onEvent } from "../bridge.js";

export class ExportTab {
  constructor(app) {
    this.app = app;
    this.exportedPath = null;
    this.els = {
      pidInput: document.getElementById("exp-pid-input"),
      refreshProcBtn: document.getElementById("exp-refresh-proc-btn"),
      layerCountInput: document.getElementById("exp-layer-count"),
      resultBadge: document.getElementById("exp-result-badge"),
      openFolderBtn: document.getElementById("exp-open-folder-btn"),
      reportBtn: document.getElementById("exp-report-btn"),
      startBtn: document.getElementById("exp-start-btn"),
      notes: document.getElementById("exp-notes"),
      previewFilename: document.getElementById("exp-preview-filename"),
      sendImportBtn: document.getElementById("exp-send-import-btn"),
      openPreviewBtn: document.getElementById("exp-open-preview-btn"),
      expandPreviewBtn: document.getElementById("exp-expand-preview-btn"),
      previewImg: document.getElementById("exp-preview-img"),
      previewEmpty: document.getElementById("exp-preview-empty"),
    };
    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;
    els.refreshProcBtn.addEventListener("click", () => callApi("refresh_processes"));
    els.openFolderBtn.addEventListener("click", () => callApi("open_full_shape_folder"));
    els.reportBtn.addEventListener("click", () => callApi("export_full_shape_report"));
    els.startBtn.addEventListener("click", () => this.startExport());
    els.layerCountInput.addEventListener("input", () => {
      els.layerCountInput.classList.remove("error");
    });

    els.openPreviewBtn.addEventListener("click", () => {
      if (this.exportedPath && this.app.ingamePreview) {
        this.app.ingamePreview.open("json", this.exportedPath);
      }
    });
    if (els.expandPreviewBtn) {
      els.expandPreviewBtn.addEventListener("click", () => {
        if (this.exportedPath && this.app.ingamePreview) {
          this.app.ingamePreview.open("json", this.exportedPath, { fullscreen: true });
        }
      });
    }
    els.sendImportBtn.addEventListener("click", async () => {
      if (!this.exportedPath) return;
      const res = await callApi("add_json_paths", [this.exportedPath]);
      if (res && res.json_files) {
        this.app.syncJsonFiles(res.json_files);
        this.app.switchTab("import");
        if (this.app.importTab) {
          this.app.importTab.selectJson(this.exportedPath);
        }
      }
    });

    onEvent("export_done", async (data) => {
      els.startBtn.disabled = false;
      if (!data) return;
      if (!data.ok) {
        els.resultBadge.style.display = "block";
        els.resultBadge.textContent = `Export failed: ${data.error || "Unknown error"}`;
        return;
      }
      this.exportedPath = data.path;
      els.resultBadge.style.display = "block";
      els.resultBadge.textContent = `Exported ${data.count} layers → ${data.name}`;
      els.sendImportBtn.disabled = false;
      els.openPreviewBtn.disabled = false;
      els.previewFilename.textContent = data.name;
      els.previewFilename.style.display = "inline-flex";

      const prev = await callApi("get_preview", "json", data.path, true);
      if (prev && prev.ok) {
        els.previewImg.src = prev.data_url;
        els.previewImg.classList.add("visible");
        els.previewEmpty.style.display = "none";
      }
    });
  }

  render() {
    this.els.pidInput.value = this.app.state.selected_pid || "";
    this.renderNotes();
  }

  renderNotes() {
    if (this.els.notes) {
      this.els.notes.textContent = this.app.tr("full_shape_notes");
    }
  }

  syncProcess(selectedPid) {
    if (this.els.pidInput) {
      this.els.pidInput.value = selectedPid || "";
    }
  }

  async startExport() {
    const count = (this.els.layerCountInput.value || "").trim();
    if (!count || parseInt(count, 10) <= 0) {
      this.els.layerCountInput.classList.add("error");
      this.els.layerCountInput.focus();
      return;
    }
    this.els.startBtn.disabled = true;
    try {
      const res = await callApi("start_full_shape_export", {
        pid_text: this.els.pidInput.value,
        layer_count: count,
      });
      if (res && !res.ok) {
        this.els.startBtn.disabled = false;
        if (res.missing_layer_count) {
          this.els.layerCountInput.classList.add("error");
        }
      }
    } catch (_) {
      this.els.startBtn.disabled = false;
    }
  }
}
