import { callApi, onEvent } from "./bridge.js";
import { CropModal } from "./crop_modal.js";
import { InGamePreviewModal } from "./ingame_preview.js";
import { SubjectModal } from "./subject_modal.js";
import { GenerateTab } from "./tabs/generate.js";
import { ImportTab } from "./tabs/import_fh6.js";
import { RegionTab } from "./tabs/region.js";
import { DrawTab } from "./tabs/draw.js";
import { TextTab } from "./tabs/text.js";
import { ExportTab } from "./tabs/export_fh6.js";

class LiquidGlassApp {
  constructor() {
    this.state = null;
    this.activeTab = "generate";
    this.logsOpen = false;
    this.generateTab = null;
    this.importTab = null;
    this.regionTab = null;
    this.drawTab = null;
    this.textTab = null;
    this.exportTab = null;
    this.ingamePreview = null;
    this.cropModal = null;
    this.subjectModal = null;

    this.els = {
      appTitle: document.getElementById("app-title"),
      versionBadge: document.getElementById("app-version-badge"),
      navDock: document.getElementById("nav-dock"),
      navIndicator: document.getElementById("nav-indicator"),
      navTabs: Array.from(document.querySelectorAll(".nav-tab")),
      tabPanels: {
        generate: document.getElementById("tab-generate"),
        import: document.getElementById("tab-import"),
        region: document.getElementById("tab-region"),
        draw: document.getElementById("tab-draw"),
        text: document.getElementById("tab-text"),
        export: document.getElementById("tab-export"),
        tutorial: document.getElementById("tab-tutorial"),
      },
      processPillBtn: document.getElementById("process-pill-btn"),
      processDot: document.getElementById("process-dot"),
      processPillText: document.getElementById("process-pill-text"),
      processPopover: document.getElementById("process-popover"),
      processRefreshBtn: document.getElementById("process-refresh-btn"),
      globalProcessSelect: document.getElementById("global-process-select"),
      langSelect: document.getElementById("lang-select"),
      updateBtn: document.getElementById("update-btn"),
      updateBtnText: document.getElementById("update-btn-text"),
      updateBadge: document.getElementById("update-badge"),
      updateModal: document.getElementById("update-modal"),
      updateModalTitle: document.getElementById("update-modal-title"),
      updateCloseBtn: document.getElementById("update-close-btn"),
      updateLaterBtn: document.getElementById("update-later-btn"),
      updateRecheckBtn: document.getElementById("update-recheck-btn"),
      updateOpenBtn: document.getElementById("update-open-btn"),
      updateInstallBtn: document.getElementById("update-install-btn"),
      updateProgressWrap: document.getElementById("update-progress-wrap"),
      updateProgressFill: document.getElementById("update-progress-fill"),
      updateProgressText: document.getElementById("update-progress-text"),
      updateMsg: document.getElementById("update-modal-msg"),
      updateChangelog: document.getElementById("update-modal-changelog"),
      statusDot: document.getElementById("status-dot"),
      statusText: document.getElementById("status-text"),
      progressFill: document.getElementById("progress-fill"),
      progressText: document.getElementById("progress-text"),
      engineBadge: document.getElementById("engine-badge"),
      toggleLogsBtn: document.getElementById("toggle-logs-btn"),
      closeLogsBtn: document.getElementById("close-logs-btn"),
      exportLogsBtn: document.getElementById("export-logs-btn"),
      logsChevron: document.getElementById("logs-chevron"),
      oledThemeBtn: document.getElementById("oled-theme-btn"),
      logDrawer: document.getElementById("log-drawer"),
      logOutput: document.getElementById("log-output"),
      tutorialBody: document.getElementById("tutorial-body"),
      openMarketBtn: document.getElementById("open-market-btn"),
    };
  }

  async init() {
    this._logLines = [];
    this._pendingProcesses = null;
    this._pendingUpdateStatus = null;
    this._bindPushEvents();
    this.state = await callApi("get_initial_state");
    this.ingamePreview = new InGamePreviewModal(this);
    this.cropModal = new CropModal(this);
    this.subjectModal = new SubjectModal(this);
    this.generateTab = new GenerateTab(this);
    this.importTab = new ImportTab(this);
    this.regionTab = new RegionTab(this);
    this.drawTab = new DrawTab(this);
    this.textTab = new TextTab(this);
    this.exportTab = new ExportTab(this);

    this.els.appTitle.textContent = this.state.display_name || "Forza Painter FH6";
    this.els.versionBadge.textContent = `v${this.state.version}`;

    this.populateLanguages();
    this.applyGlassMode("full");
    this.applyUiTheme(this.state.ui_theme || "glass", false);
    this.applyTranslations();
    this.renderProcesses();
    this.updateEngineBadge();
    this.renderInitialLogs();

    this.generateTab.render();
    this.importTab.render();
    this.regionTab.render();
    this.exportTab.render();
    this.textTab.init().catch((err) => console.error("TextTab init error:", err));

    this._bindShellEvents();
    if (this._pendingProcesses) {
      const data = this._pendingProcesses;
      this._pendingProcesses = null;
      this.state.processes = data.processes || [];
      this.state.selected_pid = data.selected_pid || "";
      this.state.selected_game = data.selected_game || "fh6";
      this.renderProcesses();
      if (this.importTab) {
        this.importTab.syncProcess(this.state.selected_game, this.state.selected_pid);
      }
      if (this.exportTab) {
        this.exportTab.syncProcess(this.state.selected_pid);
      }
    }
    if (this._pendingUpdateStatus) {
      const data = this._pendingUpdateStatus;
      this._pendingUpdateStatus = null;
      this.state.update_state = data;
      this.renderUpdateState();
      if (data && data.auto_open && data.status === "available") {
        this.openUpdateModal();
      }
    }
    this.switchTab("generate");
  }

  tr(key) {
    return (this.state && this.state.translations && this.state.translations[key]) || key;
  }

  populateLanguages() {
    const { langSelect } = this.els;
    langSelect.innerHTML = "";
    for (const item of this.state.languages || []) {
      const opt = document.createElement("option");
      opt.value = item.code;
      opt.textContent = item.name;
      langSelect.appendChild(opt);
    }
    langSelect.value = this.state.lang || "en";
  }

  applyTranslations() {
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      const text = this.tr(key);
      if (text) el.textContent = text;
    });
    document.querySelectorAll("[data-i18n-title]").forEach((el) => {
      const key = el.getAttribute("data-i18n-title");
      const text = this.tr(key);
      if (text) {
        el.title = text;
        el.setAttribute("aria-label", text);
      }
    });
    if (this.els.tutorialBody) {
      this.els.tutorialBody.textContent = this.tr("tutorial");
    }
    this.els.statusText.textContent = this.tr("ready");
    this.updateEngineBadge();
    this.renderProcesses();
    this.renderUpdateState();
    requestAnimationFrame(() => this._positionNavIndicator());
  }

  applyGlassMode(mode) {
    document.body.classList.remove("eco-mode");
    this.state.glass_mode = "full";
  }

  applyUiTheme(theme, persist = true) {
    const normalized = theme === "oled" ? "oled" : "glass";
    document.body.classList.toggle("oled-mode", normalized === "oled");
    if (this.state) this.state.ui_theme = normalized;
    if (this.els.oledThemeBtn) {
      this.els.oledThemeBtn.classList.toggle("active", normalized === "oled");
      this.els.oledThemeBtn.setAttribute("aria-pressed", normalized === "oled" ? "true" : "false");
    }
    try {
      localStorage.setItem("fp_ui_theme", normalized);
    } catch (_) {
      // Ignore storage failures
    }
    if (persist) {
      callApi("set_ui_theme", normalized).catch((err) => console.error("Theme persist error:", err));
    }
  }

  updateEngineBadge() {
    const eng = (this.state.engines || []).find((e) => e.key === this.state.selected_engine);
    this.els.engineBadge.textContent = eng ? eng.label : "GPU";
  }

  renderProcesses() {
    const procs = this.state.processes || [];
    const { processDot, processPillText, globalProcessSelect } = this.els;
    globalProcessSelect.innerHTML = "";

    if (!procs.length) {
      processDot.className = "status-dot";
      processPillText.textContent = this.tr("no_game");
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = this.tr("no_game");
      globalProcessSelect.appendChild(opt);
      return;
    }

    processDot.className = "status-dot live";
    processPillText.textContent = this.state.selected_pid || procs[0].label;
    for (const p of procs) {
      const opt = document.createElement("option");
      opt.value = p.label;
      opt.textContent = p.label;
      globalProcessSelect.appendChild(opt);
    }
    globalProcessSelect.value = this.state.selected_pid || procs[0].label;
  }

  syncJsonFiles(files) {
    this.state.json_files = files;
    if (this.importTab) {
      this.importTab.renderJsonList();
    }
  }

  renderInitialLogs() {
    const initial = (this.state.logs || []).slice(-500);
    this._logLines = [...initial];
    this.els.logOutput.textContent = this._logLines.join("\n");
    this.els.logOutput.scrollTop = this.els.logOutput.scrollHeight;
  }

  appendLog(line) {
    if (!line) return;
    const el = this.els.logOutput;
    if (!this._logLines) this._logLines = [];
    this._logLines.push(String(line));
    if (this._logLines.length > 500) {
      this._logLines.splice(0, this._logLines.length - 500);
    }
    el.textContent = this._logLines.join("\n");
    el.scrollTop = el.scrollHeight;
  }

  switchTab(tabId) {
    this.activeTab = tabId;
    for (const btn of this.els.navTabs) {
      btn.classList.toggle("active", btn.dataset.tab === tabId);
    }
    for (const [id, panel] of Object.entries(this.els.tabPanels)) {
      if (panel) panel.classList.toggle("active", id === tabId);
    }
    if (tabId === "draw" && this.drawTab) {
      this.drawTab.onTabActivated();
    }
    this._positionNavIndicator();
  }

  _positionNavIndicator() {
    const activeBtn = this.els.navTabs.find((b) => b.dataset.tab === this.activeTab);
    const indicator = this.els.navIndicator;
    if (!activeBtn || !indicator) return;
    indicator.style.width = `${activeBtn.offsetWidth}px`;
    indicator.style.transform = `translateX(${activeBtn.offsetLeft - 4}px)`;
  }

  _bindShellEvents() {
    const { els } = this;

    for (const btn of els.navTabs) {
      btn.addEventListener("click", () => this.switchTab(btn.dataset.tab));
    }
    const scheduleIndicator = () => requestAnimationFrame(() => this._positionNavIndicator());
    window.addEventListener("resize", scheduleIndicator);
    if (typeof ResizeObserver !== "undefined" && els.navDock) {
      this._navResizeObserver = new ResizeObserver(scheduleIndicator);
      this._navResizeObserver.observe(els.navDock);
    }
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(scheduleIndicator);
    }

    els.processPillBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      els.processPopover.classList.toggle("open");
    });
    document.addEventListener("click", (e) => {
      if (!els.processPopover.contains(e.target) && e.target !== els.processPillBtn) {
        els.processPopover.classList.remove("open");
      }
    });
    els.processRefreshBtn.addEventListener("click", () => callApi("refresh_processes"));
    els.globalProcessSelect.addEventListener("change", () => {
      this.state.selected_pid = els.globalProcessSelect.value;
      els.processPillText.textContent = this.state.selected_pid || this.tr("no_game");
      if (this.importTab) {
        this.importTab.syncProcess(this.state.selected_game, this.state.selected_pid);
      }
      if (this.exportTab) {
        this.exportTab.syncProcess(this.state.selected_pid);
      }
    });

    els.langSelect.addEventListener("change", async () => {
      const res = await callApi("set_language", els.langSelect.value);
      this.state.lang = res.lang;
      this.state.translations = res.translations;
      this.applyTranslations();
      this.generateTab.renderEngines();
      this.generateTab.renderGpuOptions();
      this.generateTab._updateCustomDiffUI();
      if (this.regionTab) this.regionTab.applyRegionState(this.regionTab.regionState || {});
      if (this.textTab) this.textTab.render();
      if (this.exportTab) this.exportTab.renderNotes();
    });

    els.toggleLogsBtn.addEventListener("click", () => this.toggleLogs());
    if (els.oledThemeBtn) {
      els.oledThemeBtn.addEventListener("click", () => {
        const next = (this.state && this.state.ui_theme === "oled") ? "glass" : "oled";
        this.applyUiTheme(next, true);
      });
    }
    els.closeLogsBtn.addEventListener("click", () => this.toggleLogs(false));
    els.exportLogsBtn.addEventListener("click", () => callApi("export_detailed_log"));

    els.updateBtn.addEventListener("click", () => {
      this.openUpdateModal();
      const st = this.state.update_state || {};
      if (!["downloading", "installing", "restarting"].includes(st.status)) {
        callApi("check_updates", true);
      }
    });
    els.updateCloseBtn.addEventListener("click", () => els.updateModal.classList.remove("open"));
    els.updateLaterBtn.addEventListener("click", () => els.updateModal.classList.remove("open"));
    els.updateRecheckBtn.addEventListener("click", () => callApi("check_updates", true));
    els.updateOpenBtn.addEventListener("click", () => {
      callApi("open_url", (this.state.update_state && this.state.update_state.release_url) || this.state.release_url);
    });
    els.updateInstallBtn.addEventListener("click", async () => {
      els.updateInstallBtn.disabled = true;
      els.updateRecheckBtn.disabled = true;
      try {
        const res = await callApi("install_update");
        if (res && res.ok === false) {
          els.updateInstallBtn.disabled = false;
          els.updateRecheckBtn.disabled = false;
          if (res.error) {
            els.updateMsg.textContent = res.error;
          }
        }
      } catch (err) {
        els.updateInstallBtn.disabled = false;
        els.updateRecheckBtn.disabled = false;
        if (err && err.message) {
          els.updateMsg.textContent = err.message;
        }
      }
    });

    els.openMarketBtn.addEventListener("click", () => callApi("open_url", this.state.market_url));
    if (els.updateChangelog) {
      els.updateChangelog.addEventListener("click", (e) => {
        const link = e.target && e.target.closest ? e.target.closest("a[href]") : null;
        if (!link) return;
        const href = link.getAttribute("href") || "";
        if (/^https?:\/\//i.test(href)) {
          e.preventDefault();
          callApi("open_url", href);
        }
      });
    }
  }

  _bindPushEvents() {
    onEvent("log", (data) => this.appendLog(data.line));

    onEvent("progress", (data) => {
      if (typeof data.percent === "number") {
        this.els.progressFill.style.width = `${Math.max(0, Math.min(100, data.percent))}%`;
      }
      if (typeof data.text === "string") {
        this.els.progressText.textContent = data.text;
      }
    });

    onEvent("status", (data) => {
      this.els.statusText.textContent = data.label || this.tr("ready");
      const st = data.state || "ready";
      if (st === "running") this.els.statusDot.className = "status-dot running";
      else if (st === "failed") this.els.statusDot.className = "status-dot error";
      else if (st === "stopped") this.els.statusDot.className = "status-dot warn";
      else this.els.statusDot.className = "status-dot live";
    });

    onEvent("processes_updated", (data) => {
      if (!this.state) {
        this._pendingProcesses = data;
        return;
      }
      this.state.processes = data.processes || [];
      this.state.selected_pid = data.selected_pid || "";
      this.state.selected_game = data.selected_game || "fh6";
      this.renderProcesses();
      if (this.importTab) {
        this.importTab.syncProcess(this.state.selected_game, this.state.selected_pid);
      }
      if (this.exportTab) {
        this.exportTab.syncProcess(this.state.selected_pid);
      }
    });

    onEvent("update_status", (data) => {
      if (!this.state) {
        this._pendingUpdateStatus = data;
        return;
      }
      this.state.update_state = data;
      this.renderUpdateState();
      if (data && data.auto_open && data.status === "available") {
        this.openUpdateModal();
      }
    });
  }

  toggleLogs(force) {
    this.logsOpen = typeof force === "boolean" ? force : !this.logsOpen;
    this.els.logDrawer.classList.toggle("open", this.logsOpen);
    this.els.logsChevron.textContent = this.logsOpen ? "▾" : "▴";
    if (this.logsOpen) {
      this.els.logOutput.scrollTop = this.els.logOutput.scrollHeight;
    }
  }

  renderUpdateState() {
    const st = this.state.update_state || {};
    const status = st.status || "current";
    const busy = status === "checking" || status === "downloading" || status === "installing" || status === "restarting";
    const available = status === "available";

    if (this.els.updateBadge) {
      this.els.updateBadge.classList.toggle("visible", available);
    }
    if (this.els.updateBtn) {
      this.els.updateBtn.classList.toggle("has-update", available);
      this.els.updateBtn.classList.toggle("is-busy", busy);
    }
    if (this.els.updateBtnText) {
      if (available && st.latest) {
        this.els.updateBtnText.textContent = this.tr("update_btn_available").replace("{latest}", st.latest);
      } else if (status === "checking") {
        this.els.updateBtnText.textContent = this.tr("update_checking");
      } else if (status === "downloading" || status === "installing" || status === "restarting") {
        this.els.updateBtnText.textContent = this.tr("update_installing");
      } else {
        this.els.updateBtnText.textContent = this.tr("update_btn_label");
      }
    }

    if (!this.els.updateModal) return;

    const showProgress = status === "downloading" || status === "installing" || status === "restarting";
    this.els.updateProgressWrap.style.display = showProgress ? "flex" : "none";
    this.els.updateRecheckBtn.disabled = busy;
    this.els.updateLaterBtn.disabled = status === "installing" || status === "restarting";

    if (status === "checking") {
      this.els.updateModalTitle.textContent = this.tr("update_btn_label");
      this.els.updateMsg.textContent = this.tr("update_checking");
      this.els.updateChangelog.innerHTML = "";
      this.els.updateChangelog.style.display = "none";
      this.els.updateInstallBtn.style.display = "none";
      this.els.updateOpenBtn.style.display = "inline-flex";
    } else if (status === "available") {
      this.els.updateModalTitle.textContent = this.tr("update_available_title");
      this.els.updateMsg.textContent = this.tr("update_available_message")
        .replace("{current}", st.current || this.state.version)
        .replace("{latest}", st.latest || "");
      this.els.updateChangelog.style.display = "block";
      this.els.updateChangelog.innerHTML = this._renderMarkdown(st.changelog || "No changelog section was available.");
      this.els.updateInstallBtn.style.display = st.can_auto_install ? "inline-flex" : "none";
      this.els.updateInstallBtn.disabled = false;
      this.els.updateOpenBtn.style.display = "inline-flex";
    } else if (status === "downloading") {
      const pct = typeof st.percent === "number" ? Math.max(0, Math.min(100, st.percent)) : 0;
      const mbDone = ((st.downloaded || 0) / (1024 * 1024)).toFixed(1);
      const mbTotal = st.total > 0 ? ` / ${(st.total / (1024 * 1024)).toFixed(1)} MB` : "";
      this.els.updateModalTitle.textContent = this.tr("update_available_title");
      this.els.updateMsg.textContent = this.tr("update_downloading").replace("{latest}", st.latest || "");
      this.els.updateProgressFill.style.width = `${pct.toFixed(1)}%`;
      this.els.updateProgressText.textContent = `${pct.toFixed(0)}% (${mbDone} MB${mbTotal})`;
      this.els.updateInstallBtn.style.display = "inline-flex";
      this.els.updateInstallBtn.disabled = true;
      this.els.updateOpenBtn.style.display = "none";
    } else if (status === "installing") {
      this.els.updateMsg.textContent = this.tr("update_installing");
      this.els.updateProgressFill.style.width = "100%";
      this.els.updateProgressText.textContent = "100%";
      this.els.updateInstallBtn.style.display = "inline-flex";
      this.els.updateInstallBtn.disabled = true;
      this.els.updateOpenBtn.style.display = "none";
    } else if (status === "restarting") {
      this.els.updateMsg.textContent = this.tr("update_restarting");
      this.els.updateProgressFill.style.width = "100%";
      this.els.updateProgressText.textContent = "100%";
      this.els.updateInstallBtn.style.display = "none";
      this.els.updateOpenBtn.style.display = "none";
    } else if (status === "failed") {
      this.els.updateModalTitle.textContent = this.tr("update_check_failed_title");
      this.els.updateMsg.textContent = this.tr("update_check_failed_message").replace("{error}", st.error || "");
      this.els.updateChangelog.innerHTML = "";
      this.els.updateChangelog.style.display = "none";
      this.els.updateInstallBtn.style.display = "none";
      this.els.updateOpenBtn.style.display = "inline-flex";
    } else {
      this.els.updateModalTitle.textContent = this.tr("update_btn_label");
      this.els.updateMsg.textContent = this.tr("update_current").replace("{version}", this.state.version);
      this.els.updateChangelog.innerHTML = st.changelog ? this._renderMarkdown(st.changelog) : "";
      this.els.updateChangelog.style.display = st.changelog ? "block" : "none";
      this.els.updateInstallBtn.style.display = "none";
      this.els.updateOpenBtn.style.display = "inline-flex";
    }
  }

  _renderMarkdown(md) {
    if (!md) return "";
    const esc = (s) =>
      String(s)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&#39;");

    const inline = (s) => {
      let out = esc(s);
      out = out.replace(/`([^`]+)`/g, (_, c) => `<code>${c}</code>`);
      out = out.replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>');
      out = out.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
      out = out.replace(/__([^_]+)__/g, "<strong>$1</strong>");
      out = out.replace(/(^|[^*])\*([^*]+)\*(?!\*)/g, "$1<em>$2</em>");
      out = out.replace(/(^|[^_])_([^_]+)_(?!_)/g, "$1<em>$2</em>");
      return out;
    };

    const lines = String(md).replace(/\r\n?/g, "\n").split("\n");
    const html = [];
    let inCode = false;
    let codeBuf = [];
    let listType = null;

    const closeList = () => {
      if (listType) {
        html.push(`</${listType}>`);
        listType = null;
      }
    };

    for (const line of lines) {
      if (line.trim().startsWith("```")) {
        closeList();
        if (inCode) {
          html.push(`<pre><code>${esc(codeBuf.join("\n"))}</code></pre>`);
          codeBuf = [];
          inCode = false;
        } else {
          inCode = true;
        }
        continue;
      }
      if (inCode) {
        codeBuf.push(line);
        continue;
      }

      const trimmed = line.trim();
      if (!trimmed) {
        closeList();
        continue;
      }

      const heading = trimmed.match(/^(#{1,4})\s+(.+)$/);
      if (heading) {
        closeList();
        const lvl = heading[1].length;
        html.push(`<h${lvl}>${inline(heading[2])}</h${lvl}>`);
        continue;
      }

      if (/^([-*_])\1{2,}$/.test(trimmed)) {
        closeList();
        html.push("<hr>");
        continue;
      }

      const quote = trimmed.match(/^>\s?(.*)$/);
      if (quote) {
        closeList();
        html.push(`<blockquote>${inline(quote[1])}</blockquote>`);
        continue;
      }

      const ul = trimmed.match(/^[-*+]\s+(.+)$/);
      if (ul) {
        if (listType !== "ul") {
          closeList();
          listType = "ul";
          html.push("<ul>");
        }
        html.push(`<li>${inline(ul[1])}</li>`);
        continue;
      }

      const ol = trimmed.match(/^\d+\.\s+(.+)$/);
      if (ol) {
        if (listType !== "ol") {
          closeList();
          listType = "ol";
          html.push("<ol>");
        }
        html.push(`<li>${inline(ol[1])}</li>`);
        continue;
      }

      closeList();
      html.push(`<p>${inline(trimmed)}</p>`);
    }

    if (inCode) {
      html.push(`<pre><code>${esc(codeBuf.join("\n"))}</code></pre>`);
    }
    closeList();
    return html.join("");
  }

  openUpdateModal() {
    this.renderUpdateState();
    this.els.updateModal.classList.add("open");
  }
}

window.addEventListener("DOMContentLoaded", () => {
  try {
    if (localStorage.getItem("fp_ui_theme") === "oled") {
      document.body.classList.add("oled-mode");
    }
  } catch (_) {
    // Ignore
  }
  const app = new LiquidGlassApp();
  app.init().catch((err) => console.error("UI init error:", err));
});
