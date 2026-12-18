import { callApi, onEvent } from "../bridge.js";

export class ImportTab {
  constructor(app) {
    this.app = app;
    this.selectedJsonPath = null;
    this.advancedOpen = false;
    this.els = {
      gameSelect: document.getElementById("imp-game-select"),
      pidInput: document.getElementById("imp-pid-input"),
      refreshProcBtn: document.getElementById("imp-refresh-proc-btn"),
      layerCountInput: document.getElementById("imp-layer-count"),
      useOutputsBtn: document.getElementById("imp-use-outputs-btn"),
      addJsonBtn: document.getElementById("imp-add-json-btn"),
      jsonList: document.getElementById("imp-json-list"),
      advancedBtn: document.getElementById("imp-advanced-btn"),
      advancedBody: document.getElementById("imp-advanced-body"),
      adminBanner: document.getElementById("imp-admin-banner"),
      countAddr: document.getElementById("imp-count-addr"),
      tableAddr: document.getElementById("imp-table-addr"),
      autoLocateBtn: document.getElementById("imp-auto-locate-btn"),
      startBtn: document.getElementById("imp-start-btn"),
      previewImg: document.getElementById("imp-preview-img"),
      previewEmpty: document.getElementById("imp-preview-empty"),
      previewName: document.getElementById("imp-preview-filename"),
      cropBtn: document.getElementById("imp-crop-btn"),
      openPreviewBtn: document.getElementById("imp-open-preview-btn"),
      expandPreviewBtn: document.getElementById("imp-expand-preview-btn"),
    };
    this._bindEvents();
  }

  _bindEvents() {
    const { els } = this;
    els.refreshProcBtn.addEventListener("click", () => callApi("refresh_processes"));
    els.useOutputsBtn.addEventListener("click", async () => {
      const res = await callApi("use_generated_outputs");
      if (res) {
        this.app.syncJsonFiles(res.json_files || []);
      }
    });
    els.addJsonBtn.addEventListener("click", () => this.pickJsonFiles());
    els.advancedBtn.addEventListener("click", () => this.toggleAdvanced());
    els.autoLocateBtn.addEventListener("click", () => this.startAutoLocate());
    els.startBtn.addEventListener("click", () => this.startImport());
    els.layerCountInput.addEventListener("input", () => {
      els.layerCountInput.classList.remove("error");
    });
    if (els.openPreviewBtn) {
      els.openPreviewBtn.addEventListener("click", () => this.openInGamePreview());
    }
    if (els.cropBtn) {
      els.cropBtn.addEventListener("click", () => {
        if (this.selectedJsonPath && this.app.cropModal) {
          this.app.cropModal.open("json", this.selectedJsonPath);
        }
      });
    }
    if (els.expandPreviewBtn) {
      els.expandPreviewBtn.addEventListener("click", () => this.openInGamePreview({ fullscreen: true }));
    }
    if (els.previewImg) {
      els.previewImg.addEventListener("dblclick", () => this.openInGamePreview());
    }

    onEvent("json_files_updated", (data) => {
      this.app.syncJsonFiles(data.json_files || []);
      if (data.added && data.added.length) {
        this.selectJson(data.added[0]);
      }
    });

    onEvent("outputs_updated", (data) => {
      this.app.syncJsonFiles(data.json_files || []);
    });

    onEvent("auto_locate_done", (data) => {
      if (data && data.ok) {
        if (data.count_address) els.countAddr.value = data.count_address;
        if (data.table_address) els.tableAddr.value = data.table_address;
      }
    });
  }

  render() {
    const { els } = this;
    els.gameSelect.innerHTML = "";
    for (const profile of this.app.state.game_profiles || ["fh6"]) {
      const opt = document.createElement("option");
      opt.value = profile;
      opt.textContent = profile;
      els.gameSelect.appendChild(opt);
    }
    els.gameSelect.value = this.app.state.selected_game || "fh6";
    els.pidInput.value = this.app.state.selected_pid || "";
    els.adminBanner.style.display = this.app.state.is_admin ? "none" : "flex";
    this.renderJsonList();
  }

  syncProcess(selectedGame, selectedPid) {
    if (selectedGame) this.els.gameSelect.value = selectedGame;
    this.els.pidInput.value = selectedPid || "";
  }

  async pickJsonFiles() {
    const res = await callApi("pick_json_files");
    if (res) {
      this.app.syncJsonFiles(res.json_files || []);
      if (res.added && res.added.length) {
        await this.selectJson(res.added[0]);
      }
    }
  }

  renderJsonList() {
    const { jsonList } = this.els;
    const files = this.app.state.json_files || [];
    jsonList.innerHTML = "";
    if (!files.length) {
      const empty = document.createElement("div");
      empty.className = "muted-text";
      empty.style.padding = "6px 8px";
      empty.textContent = this.app.tr("preview_hint");
      jsonList.appendChild(empty);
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
      rm.className = "queue-remove";
      rm.type = "button";
      rm.textContent = "✕";
      rm.addEventListener("click", async (e) => {
        e.stopPropagation();
        const res = await callApi("remove_json", item.path);
        this.app.state.json_files = res.json_files || [];
        if (this.selectedJsonPath === item.path) {
          this.selectedJsonPath = null;
          this.clearPreview();
        }
        this.renderJsonList();
      });

      row.addEventListener("click", () => this.selectJson(item.path));
      row.append(name, rm);
      jsonList.appendChild(row);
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
      this.els.previewName.textContent = path.split(/[\\/]/).pop();
      this.els.previewName.style.display = "inline-flex";
    }
  }

  clearPreview() {
    this.els.previewImg.classList.remove("visible");
    this.els.previewImg.removeAttribute("src");
    this.els.previewEmpty.style.display = "block";
    this.els.previewName.style.display = "none";
  }

  openInGamePreview(options = {}) {
    if (!this.app.ingamePreview) return;
    if (this.selectedJsonPath) {
      this.app.ingamePreview.open("json", this.selectedJsonPath, options);
    } else {
      this.app.ingamePreview.openFilePicker();
    }
  }

  toggleAdvanced() {
    this.advancedOpen = !this.advancedOpen;
    this.els.advancedBody.classList.toggle("open", this.advancedOpen);
    this.els.advancedBtn.textContent = this.app.tr(this.advancedOpen ? "hide_advanced" : "show_advanced");
  }

  async startAutoLocate() {
    await callApi("start_auto_locate", {
      game: this.els.gameSelect.value,
      pid_text: this.els.pidInput.value,
      layer_count: this.els.layerCountInput.value.trim(),
    });
  }

  async startImport() {
    const res = await callApi("start_import", {
      game: this.els.gameSelect.value,
      pid_text: this.els.pidInput.value,
      layer_count: this.els.layerCountInput.value.trim(),
      selected_json: this.selectedJsonPath,
      count_address: this.els.countAddr.value.trim(),
      table_address: this.els.tableAddr.value.trim(),
    });
    if (res && res.missing_layer_count) {
      this.els.layerCountInput.classList.add("error");
      this.els.layerCountInput.focus();
    }
  }
}
