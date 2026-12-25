import { renderMarkdown } from "./markdown.js";

const tauri = window.__TAURI__;
const invoke = (cmd, args = {}) => tauri.core.invoke(cmd, args);
const listen = (event, handler) => tauri.event.listen(event, handler);

const state = {
  config: null,
  status: null,
  defaults: null,
  guides: [],
  selectedGuideId: null,
  guideCategory: "Alle",
  guideStatusFilter: "all",
  guideQuery: "",
  toastTimer: null,
  resetArmed: false,
};

const $ = (id) => document.getElementById(id);

function showToast(message, isError = false) {
  const el = $("toast");
  el.textContent = message;
  el.classList.toggle("error", isError);
  el.classList.remove("hidden");
  clearTimeout(state.toastTimer);
  state.toastTimer = setTimeout(() => el.classList.add("hidden"), 3200);
}

function setSettingsFeedback(message, isError = false) {
  const el = $("settings-feedback");
  if (!message) {
    el.classList.add("hidden");
    return;
  }
  el.textContent = message;
  el.className = `alert ${isError ? "alert-error" : "alert-success"}`;
}

function formatElapsed(startedUnix) {
  if (!startedUnix) return "";
  const nowSec = Math.floor(Date.now() / 1000);
  const diff = Math.max(0, nowSec - startedUnix);
  const h = Math.floor(diff / 3600);
  const m = Math.floor((diff % 3600) / 60);
  const s = diff % 60;
  const pad = (n) => String(n).padStart(2, "0");
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)} vergangen` : `${pad(m)}:${pad(s)} vergangen`;
}

function switchTab(tab) {
  document.querySelectorAll(".nav-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.tab === tab);
  });
  document.querySelectorAll(".view").forEach((view) => {
    view.classList.toggle("active", view.id === `view-${tab}`);
  });
}

function renderStatus() {
  const st = state.status;
  const cfg = state.config;
  if (!st || !cfg) return;

  // Sidebar live indicators
  const gameDot = $("sidebar-game-dot");
  const gameText = $("sidebar-game-text");
  if (st.game_running) {
    gameDot.className = "dot live";
    gameText.textContent = st.waiting_for_log ? "Spiel startet …" : "Spiel aktiv";
  } else {
    gameDot.className = "dot";
    gameText.textContent = "Warte auf Spiel";
  }

  const dcDot = $("sidebar-discord-dot");
  const dcText = $("sidebar-discord-text");
  if (!st.discord_enabled) {
    dcDot.className = "dot";
    dcText.textContent = "Discord: Aus";
  } else if (st.discord_state === "connected") {
    dcDot.className = "dot ok";
    dcText.textContent = "Discord: Verbunden";
  } else if (st.discord_state === "reconnecting") {
    dcDot.className = "dot err";
    dcText.textContent = "Discord: Getrennt";
  } else {
    dcDot.className = "dot warn";
    dcText.textContent = "Discord: Bereit";
  }

  // Master toggle & quick chips
  $("dash-discord-enabled").checked = cfg.discord.enabled;
  document.querySelectorAll(".toggle-chip").forEach((chip) => {
    const key = chip.dataset.quick;
    chip.classList.toggle("active", Boolean(cfg.discord[key]));
  });

  // Error banner
  const errBanner = $("dash-error-banner");
  if (st.error) {
    errBanner.textContent = `Hinweis: ${st.error}`;
    errBanner.classList.remove("hidden");
  } else {
    errBanner.classList.add("hidden");
  }

  // Discord preview card
  const pv = st.preview;
  const badge = $("preview-badge");
  badge.textContent = st.preview_is_live ? "Live" : "Beispiel-Vorschau";
  badge.classList.toggle("live", st.preview_is_live);

  $("preview-art-wrap").classList.toggle("hidden", !pv.show_large_image);
  $("preview-art").title = pv.large_text || "";
  $("preview-title").textContent = pv.title;

  const detailsEl = $("preview-details");
  detailsEl.textContent = pv.details || "";
  detailsEl.classList.toggle("hidden", !pv.details);

  const stateEl = $("preview-state");
  stateEl.textContent = pv.state || "";
  stateEl.classList.toggle("hidden", !pv.state);

  const timerEl = $("preview-timer");
  const elapsedText = formatElapsed(pv.started_unix);
  timerEl.textContent = elapsedText;
  timerEl.classList.toggle("hidden", !elapsedText);

  const btnContainer = $("preview-buttons");
  btnContainer.innerHTML = "";
  if (pv.buttons && pv.buttons.length > 0) {
    pv.buttons.forEach((b) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "discord-preview-btn";
      btn.textContent = b.label;
      btn.title = b.url;
      btn.addEventListener("click", () => {
        invoke("open_external_url", { url: b.url }).catch((e) => showToast(String(e), true));
      });
      btnContainer.appendChild(btn);
    });
    btnContainer.classList.remove("hidden");
  } else {
    btnContainer.classList.add("hidden");
  }

  // Status list
  $("status-game").textContent = st.game_running
    ? st.waiting_for_log
      ? "Läuft (warte auf aktuelle Player.log …)"
      : "Läuft (PranexWorld-DW3.exe)"
    : "Warte auf PranexWorld-DW3.exe";
  $("status-discord").textContent = st.discord_message;
  $("status-location").textContent = st.location || "—";
  $("status-battle").textContent = st.battle || "—";
  $("status-party").textContent = st.party || "—";
  $("status-team").textContent = st.team.length ? st.team.join(" · ") : "—";

  // Paths
  $("dash-log-path").textContent = st.log_path || "Nicht gesetzt";
  const logBadge = $("dash-log-badge");
  logBadge.textContent = st.log_exists ? "Player.log gefunden" : "Noch nicht vorhanden";
  logBadge.className = `pill ${st.log_exists ? "ok" : "warn"}`;
  $("settings-config-path").textContent = st.config_path;
}

function populateSettingsForm() {
  const cfg = state.config;
  if (!cfg) return;

  $("set-enabled").checked = cfg.discord.enabled;
  $("set-show-location").checked = cfg.discord.show_location;
  $("set-show-battle").checked = cfg.discord.show_battle;
  $("set-show-party").checked = cfg.discord.show_party;
  $("set-show-team").checked = cfg.discord.show_team;
  $("set-show-elapsed").checked = cfg.discord.show_elapsed;

  const usePortalName = cfg.discord.activity_name === "";
  $("set-use-portal-name").checked = usePortalName;
  $("set-activity-name").value = usePortalName ? "" : cfg.discord.activity_name || "";
  $("set-activity-name").disabled = usePortalName;

  $("set-website-url").value = cfg.discord.website_url || "";
  $("set-discord-url").value = cfg.discord.discord_url || "";
  $("set-application-id").value = cfg.discord.application_id || "";

  const li = cfg.discord.large_image;
  const modeSelect = $("set-large-image-mode");
  if (li === null || li === undefined) {
    modeSelect.value = "default";
    $("set-large-image-key").value = "";
  } else if (li === "") {
    modeSelect.value = "none";
    $("set-large-image-key").value = "";
  } else {
    modeSelect.value = "custom";
    $("set-large-image-key").value = li;
  }
  syncLargeImageField();

  $("set-small-image").value = cfg.discord.small_image || "";
  $("set-log-path").value = cfg.log_path || "";
}

function syncLargeImageField() {
  const isCustom = $("set-large-image-mode").value === "custom";
  $("field-large-image-key").classList.toggle("hidden", !isCustom);
}

function readSettingsForm() {
  const cfg = structuredClone(state.config);
  cfg.discord.enabled = $("set-enabled").checked;
  cfg.discord.show_location = $("set-show-location").checked;
  cfg.discord.show_battle = $("set-show-battle").checked;
  cfg.discord.show_party = $("set-show-party").checked;
  cfg.discord.show_team = $("set-show-team").checked;
  cfg.discord.show_elapsed = $("set-show-elapsed").checked;

  if ($("set-use-portal-name").checked) {
    cfg.discord.activity_name = "";
  } else {
    const trimmed = $("set-activity-name").value.trim();
    cfg.discord.activity_name =
      !trimmed || trimmed === state.defaults?.activity_name ? null : trimmed;
  }

  const website = $("set-website-url").value.trim();
  cfg.discord.website_url = website || null;

  const discordUrl = $("set-discord-url").value.trim();
  cfg.discord.discord_url = discordUrl || null;

  const appId = $("set-application-id").value.trim();
  cfg.discord.application_id = appId || state.defaults?.application_id || "1584139893821673604";

  const mode = $("set-large-image-mode").value;
  if (mode === "default") {
    cfg.discord.large_image = null;
  } else if (mode === "none") {
    cfg.discord.large_image = "";
  } else {
    cfg.discord.large_image = $("set-large-image-key").value.trim();
  }

  const smallImage = $("set-small-image").value.trim();
  cfg.discord.small_image = smallImage || null;

  const logPath = $("set-log-path").value.trim();
  cfg.log_path = logPath || null;

  return cfg;
}

async function applyConfig(nextConfig, toastMsg = null) {
  try {
    const res = await invoke("save_config", { config: nextConfig });
    state.config = res.config;
    state.status = res.status;
    state.defaults = res.defaults;
    renderStatus();
    populateSettingsForm();
    setSettingsFeedback("");
    if (toastMsg) showToast(toastMsg);
  } catch (err) {
    const msg = String(err);
    setSettingsFeedback(msg, true);
    showToast(msg, true);
    populateSettingsForm();
  }
}

async function saveQuickToggle(field, value) {
  if (!state.config) return;
  const next = structuredClone(state.config);
  next.discord[field] = value;
  await applyConfig(next);
}

/* Guides */
function filteredGuides() {
  const q = state.guideQuery.trim().toLowerCase();
  return state.guides.filter((g) => {
    if (state.guideCategory !== "Alle" && g.category !== state.guideCategory) {
      return false;
    }
    if (state.guideStatusFilter === "open" && (!g.checkable || g.completed)) {
      return false;
    }
    if (state.guideStatusFilter === "done" && (!g.checkable || !g.completed)) {
      return false;
    }
    if (!q) return true;
    return (
      g.title.toLowerCase().includes(q) ||
      g.category.toLowerCase().includes(q) ||
      g.summary.toLowerCase().includes(q) ||
      g.body.toLowerCase().includes(q)
    );
  });
}

async function toggleGuideCompleted(guide) {
  if (!guide || !guide.checkable) return;
  try {
    const nextDone = !guide.completed;
    state.guides = await invoke("set_guide_completed", {
      id: guide.id,
      completed: nextDone,
    });
    renderGuides(true);
    showToast(nextDone ? `„${guide.title}“ als erledigt markiert.` : `„${guide.title}“ wieder offen.`);
  } catch (err) {
    showToast(String(err), true);
  }
}

function renderGuides(preserveScroll = false) {
  const checkableAll = state.guides.filter((g) => g.checkable);
  const completedAll = checkableAll.filter((g) => g.completed).length;
  $("guides-count").textContent = `${completedAll}/${checkableAll.length}`;

  const cats = ["Alle", ...new Set(state.guides.map((g) => g.category))];
  if (!cats.includes(state.guideCategory)) {
    state.guideCategory = "Alle";
  }

  const scope =
    state.guideCategory === "Alle"
      ? checkableAll
      : checkableAll.filter((g) => g.category === state.guideCategory);
  const scopeTotal = scope.length;
  const scopeDone = scope.filter((g) => g.completed).length;
  const pct = scopeTotal > 0 ? Math.round((scopeDone / scopeTotal) * 100) : 0;
  const labelPrefix = state.guideCategory === "Alle" ? "Fortschritt" : state.guideCategory;
  $("guides-progress-text").textContent =
    scopeTotal > 0 ? `${labelPrefix}: ${scopeDone} / ${scopeTotal} erledigt` : `${labelPrefix}: Infobereich`;
  $("guides-progress-pct").textContent = scopeTotal > 0 ? `${pct} %` : "";
  $("guides-progress-fill").style.width = `${pct}%`;

  document.querySelectorAll("#guides-status-filter .filter-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.filter === state.guideStatusFilter);
  });

  const catEl = $("guides-categories");
  catEl.innerHTML = "";
  cats.forEach((cat) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `cat-pill ${cat === state.guideCategory ? "active" : ""}`;
    btn.textContent = cat;
    btn.addEventListener("click", () => {
      state.guideCategory = cat;
      renderGuides();
    });
    catEl.appendChild(btn);
  });

  const visible = filteredGuides();
  if (visible.length && !visible.some((g) => g.id === state.selectedGuideId)) {
    state.selectedGuideId = visible[0].id;
  }

  const listEl = $("guides-list");
  listEl.innerHTML = "";
  if (!visible.length) {
    const empty = document.createElement("div");
    empty.className = "guide-empty";
    empty.textContent =
      state.guideStatusFilter === "done"
        ? "Noch keine Guides als erledigt markiert."
        : state.guideStatusFilter === "open"
          ? "Alle Guides in dieser Ansicht sind erledigt!"
          : "Keine passenden Guides gefunden.";
    listEl.appendChild(empty);
    $("guide-reader").innerHTML = `<div class="guide-empty">Kein Guide ausgewählt.</div>`;
    return;
  }

  visible.forEach((g) => {
    const item = document.createElement("div");
    item.className = `guide-item ${g.id === state.selectedGuideId ? "active" : ""} ${g.completed ? "completed" : ""}`;
    item.setAttribute("role", "button");
    item.tabIndex = 0;

    const extBadge = g.source === "external" ? `<span class="guide-ext">Eigen</span>` : "";
    const content = document.createElement("div");
    content.className = "guide-item-content";
    content.innerHTML = `
      <div class="guide-item-meta">
        <span class="guide-cat"></span>
        ${extBadge}
      </div>
      <div class="guide-item-title"></div>
      <div class="guide-item-summary"></div>
    `;
    content.querySelector(".guide-cat").textContent = g.category;
    content.querySelector(".guide-item-title").textContent = g.title;
    content.querySelector(".guide-item-summary").textContent = g.summary || "";
    item.appendChild(content);

    if (g.checkable) {
      const checkBtn = document.createElement("button");
      checkBtn.type = "button";
      checkBtn.className = `guide-check-btn ${g.completed ? "checked" : ""}`;
      checkBtn.textContent = "✓";
      checkBtn.title = g.completed ? "Als offen markieren" : "Als erledigt markieren";
      checkBtn.setAttribute("aria-pressed", String(g.completed));
      checkBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        toggleGuideCompleted(g);
      });
      item.appendChild(checkBtn);
    }

    const openGuide = () => {
      state.selectedGuideId = g.id;
      renderGuides();
    };
    item.addEventListener("click", openGuide);
    item.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openGuide();
      }
    });
    listEl.appendChild(item);
  });

  const current = visible.find((g) => g.id === state.selectedGuideId) || visible[0];
  const reader = $("guide-reader");
  const prevScroll = preserveScroll ? reader.scrollTop : 0;
  reader.innerHTML = "";

  if (current.checkable) {
    const bar = document.createElement("div");
    bar.className = "guide-reader-bar";
    const meta = document.createElement("div");
    meta.className = "guide-reader-meta";
    const catTag = document.createElement("span");
    catTag.className = "guide-cat";
    catTag.textContent = current.category;
    meta.appendChild(catTag);
    if (current.completed) {
      const donePill = document.createElement("span");
      donePill.className = "pill ok";
      donePill.textContent = "Erledigt";
      meta.appendChild(donePill);
    }
    const toggleBtn = document.createElement("button");
    toggleBtn.type = "button";
    toggleBtn.className = `btn btn-sm ${current.completed ? "btn-done" : "btn-secondary"}`;
    toggleBtn.textContent = current.completed ? "✓ Erledigt (zurücksetzen)" : "○ Als erledigt markieren";
    toggleBtn.addEventListener("click", () => toggleGuideCompleted(current));
    bar.appendChild(meta);
    bar.appendChild(toggleBtn);
    reader.appendChild(bar);
  }

  const bodyWrap = document.createElement("div");
  bodyWrap.innerHTML = renderMarkdown(current.body);
  reader.appendChild(bodyWrap);
  reader.scrollTop = prevScroll;
}

async function loadGuides(showNotice = false) {
  try {
    state.guides = await invoke("list_guides");
    renderGuides();
    if (showNotice) showToast(`${state.guides.length} Guides geladen.`);
  } catch (err) {
    showToast(String(err), true);
  }
}

async function runDiscordTest() {
  try {
    const msg = await invoke("test_discord");
    setSettingsFeedback(msg, false);
    showToast("Discord-Verbindung erfolgreich getestet.");
  } catch (err) {
    const msg = String(err);
    setSettingsFeedback(msg, true);
    showToast(msg, true);
  }
}

function wireEvents() {
  document.querySelectorAll(".nav-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  $("dash-open-guides").addEventListener("click", () => switchTab("guides"));

  $("dash-discord-enabled").addEventListener("change", (e) => {
    saveQuickToggle("enabled", e.target.checked);
  });

  document.querySelectorAll(".toggle-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      const key = chip.dataset.quick;
      saveQuickToggle(key, !state.config.discord[key]);
    });
  });

  [
    ["set-enabled", "enabled"],
    ["set-show-location", "show_location"],
    ["set-show-battle", "show_battle"],
    ["set-show-party", "show_party"],
    ["set-show-team", "show_team"],
    ["set-show-elapsed", "show_elapsed"],
  ].forEach(([id, field]) => {
    $(id).addEventListener("change", (e) => saveQuickToggle(field, e.target.checked));
  });

  $("set-use-portal-name").addEventListener("change", (e) => {
    $("set-activity-name").disabled = e.target.checked;
    if (e.target.checked) {
      $("set-activity-name").value = "";
    }
  });

  $("set-large-image-mode").addEventListener("change", syncLargeImageField);

  $("btn-default-appid").addEventListener("click", () => {
    $("set-application-id").value = state.defaults?.application_id || "1584139893821673604";
  });

  $("btn-save-settings").addEventListener("click", () => {
    applyConfig(readSettingsForm(), "Einstellungen gespeichert.");
  });

  $("btn-test-discord").addEventListener("click", runDiscordTest);
  $("dash-test-discord").addEventListener("click", runDiscordTest);

  $("btn-open-config").addEventListener("click", () => {
    invoke("open_config_file").catch((err) => showToast(String(err), true));
  });

  $("btn-reload-config").addEventListener("click", async () => {
    try {
      const res = await invoke("reload_config");
      state.config = res.config;
      state.status = res.status;
      renderStatus();
      populateSettingsForm();
      setSettingsFeedback("config.toml wurde neu geladen.", false);
      showToast("Konfiguration neu geladen.");
    } catch (err) {
      setSettingsFeedback(String(err), true);
      showToast(String(err), true);
    }
  });

  $("btn-reset-config").addEventListener("click", async () => {
    const btn = $("btn-reset-config");
    if (!state.resetArmed) {
      state.resetArmed = true;
      btn.textContent = "Wirklich zurücksetzen?";
      setTimeout(() => {
        state.resetArmed = false;
        btn.textContent = "Standardwerte";
      }, 4000);
      return;
    }
    state.resetArmed = false;
    btn.textContent = "Standardwerte";
    try {
      const res = await invoke("reset_config");
      state.config = res.config;
      state.status = res.status;
      renderStatus();
      populateSettingsForm();
      setSettingsFeedback("Standardwerte wiederhergestellt.", false);
      showToast("Auf Standardwerte zurückgesetzt.");
    } catch (err) {
      showToast(String(err), true);
    }
  });

  $("guides-search").addEventListener("input", (e) => {
    state.guideQuery = e.target.value;
    renderGuides();
  });

  document.querySelectorAll("#guides-status-filter .filter-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.guideStatusFilter = btn.dataset.filter;
      renderGuides();
    });
  });

  $("btn-open-guides-dir").addEventListener("click", () => {
    invoke("open_guides_dir").catch((err) => showToast(String(err), true));
  });

  $("btn-reload-guides").addEventListener("click", () => loadGuides(true));

  $("guide-reader").addEventListener("click", (e) => {
    const link = e.target.closest("a[data-external-url]");
    if (!link) return;
    e.preventDefault();
    invoke("open_external_url", { url: link.dataset.externalUrl }).catch((err) =>
      showToast(String(err), true),
    );
  });

  $("btn-quit").addEventListener("click", () => {
    invoke("quit_app").catch((err) => showToast(String(err), true));
  });
}

async function init() {
  wireEvents();
  try {
    const res = await invoke("get_state");
    state.config = res.config;
    state.status = res.status;
    state.defaults = res.defaults;
    $("app-version").textContent = `v${res.defaults.version} · von Sharkey`;
    renderStatus();
    populateSettingsForm();
  } catch (err) {
    showToast(`Fehler beim Laden: ${err}`, true);
  }

  await loadGuides(false);

  await listen("status-updated", (event) => {
    state.status = event.payload;
    renderStatus();
  });

  await listen("state-updated", (event) => {
    state.config = event.payload.config;
    state.status = event.payload.status;
    renderStatus();
    populateSettingsForm();
  });

  // Refresh elapsed timer every second on the Discord preview card.
  setInterval(() => {
    const started = state.status?.preview?.started_unix;
    if (started) {
      $("preview-timer").textContent = formatElapsed(started);
    }
  }, 1000);
}

init();
