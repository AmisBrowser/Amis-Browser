// Amis Store: Rust-backed catalog, XPI installs, custom extensions.
// Loaded as an external chrome script: inline scripts are blocked by the
// default CSP of chrome documents, external chrome: scripts are allowed.
"use strict";

(function () {
  const API = "https://addons.mozilla.org/api/v5/addons/search/";
  const XPI_BASE = "https://addons.mozilla.org/firefox/downloads/latest/";
  function configuredBackend() {
    try {
      const win = Services.wm.getMostRecentWindow("navigator:browser");
      const state = win && win.__amisBackend;
      if (state && state.token) return { state };
    } catch (_) {}
    return null;
  }

  // Curated, always-available catalog. Works with no network and no backend:
  // the store is never empty, and every card installs a signed AMO XPI.
  const CATALOG = [
    { slug: "ublock-origin", name: "uBlock Origin", summary: "Наконец-то, быстрый и эффективный блокировщик для браузеров.", author: "Raymond Hill", rating: 4.8, users: 11913256, tags: ["privacy"] },
    { slug: "privacy-badger17", name: "Privacy Badger", summary: "Автоматически учится блокировать скрытые трекеры. Сделан EFF.", author: "EFF Technologists", rating: 4.8, users: 1990338, tags: ["privacy"] },
    { slug: "darkreader", name: "Dark Reader", summary: "Тёмная тема для каждого сайта. Берегите зрение при ночном просмотре.", author: "Dark Reader Ltd", rating: 4.5, users: 1398985, tags: ["appearance"] },
    { slug: "bitwarden-password-manager", name: "Bitwarden", summary: "Безопасный и бесплатный менеджер паролей для всех устройств.", author: "Bitwarden Inc.", rating: 4.6, users: 1085208, tags: ["password"] },
    { slug: "video-downloadhelper", name: "Video DownloadHelper", summary: "Скачивайте видео из интернета. Просто, умно и без слежки.", author: "vdh", rating: 4.3, users: 1906232, tags: ["tools", "youtube"] },
    { slug: "sponsorblock", name: "SponsorBlock", summary: "Пропускает спонсорские вставки в видео на YouTube.", author: "Ajay (SponsorBlock)", rating: 4.8, users: 840264, tags: ["youtube"] },
    { slug: "tampermonkey", name: "Tampermonkey", summary: "Самый популярный менеджер пользовательских скриптов.", author: "Jan Biniok", rating: 4.7, users: 861626, tags: ["tools"] },
    { slug: "enhancer-for-youtube", name: "Enhancer for YouTube", summary: "Больше удобства и контроля при просмотре YouTube.", author: "Max RF", rating: 4.7, users: 630817, tags: ["youtube"] },
    { slug: "grammarly-1", name: "Grammarly", summary: "ИИ-помощник для письма: грамматика, стиль и генерация текста.", author: "Grammarly", rating: 4.1, users: 540978, tags: ["tools"] },
    { slug: "clearurls", name: "ClearURLs", summary: "Автоматически удаляет трекинговые параметры из ссылок.", author: "Kevin", rating: 4.2, users: 516342, tags: ["privacy"] },
    { slug: "lastpass-password-manager", name: "LastPass", summary: "Хранение паролей и безопасный доступ с любого устройства.", author: "LastPass", rating: 3.7, users: 398237, tags: ["password"] },
    { slug: "decentraleyes", name: "Decentraleyes", summary: "Защищает от отслеживания через централизованные CDN.", author: "Thomas Rientjes", rating: 4.8, users: 251760, tags: ["privacy"] },
    { slug: "violentmonkey", name: "Violentmonkey", summary: "Поддержка пользовательских скриптов (userscripts) с открытым кодом.", author: "Gerald", rating: 4.7, users: 221342, tags: ["tools"] },
    { slug: "cookie-autodelete", name: "Cookie AutoDelete", summary: "Удаляет куки закрытых вкладок, сохраняя доверенные сайты.", author: "CAD Team", rating: 4.5, users: 159496, tags: ["privacy"] },
    { slug: "tabliss", name: "Tabliss", summary: "Красивая страница новой вкладки с настраиваемыми фонами и виджетами.", author: "tabliss.io", rating: 4.6, users: 76618, tags: ["appearance"] },
  ];

  const grid = document.getElementById("grid");
  const chips = document.getElementById("chips");
  const input = document.getElementById("q");
  const statusEl = document.getElementById("status");
  const countEl = document.getElementById("count");

  const modal = document.getElementById("add-modal");
  const backendNote = document.getElementById("backend-note");
  const manifestInput = document.getElementById("manifest");
  const selfStatusEl = document.getElementById("self-status");
  const installSelfButton = document.getElementById("install-self");
  const storeFileInput = document.getElementById("store-file");
  const storeNameInput = document.getElementById("store-name");
  const storeDescInput = document.getElementById("store-desc");
  const storeStatusEl = document.getElementById("store-status");
  const submitStoreButton = document.getElementById("submit-store");
  const modeSwitch = document.getElementById("mode-switch");
  const selfSection = document.getElementById("mode-self");
  const storeSection = document.getElementById("mode-store");

  let activeTag = "all";
  let requestSeq = 0;
  let searchTimer = 0;
  let rendered = false;
  let backend = null;
  let backendToken = "";

  const backendCheck = findBackend().then(function (info) {
    backend = info ? info.base : null;
    backendToken = info ? (info.token || "") : "";
    updateBackendNote();
    return info;
  });

  function resolveBackendPath(name, wantDir, kind) {
    try {
      if (typeof name !== "string" || !name) return null;
      // The backend only returns plain basenames. Reject absolute paths and
      // traversal instead of trying to "fix" them.
      if (name !== name.trim()) return null;
      if (!/^[A-Za-z0-9][A-Za-z0-9._@-]{0,159}$/.test(name)) return null;
      if (name.includes("..")) return null;
      if (kind !== "store_xpi" && kind !== "custom_xpi" && kind !== "custom_dir") return null;

      const prof = Services.dirsvc.get("ProfD", Ci.nsIFile);
      prof.append("amis-backend");
      const file = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      file.initWithPath(prof.path);
      if (kind === "store_xpi") {
        file.append("store");
        file.append("xpi");
        file.append(name);
      } else {
        file.append("custom");
        file.append(name);
      }
      const base = file.parent.path.replace(/\//g, "\\").toLowerCase();
      if (!file.exists()) return null;
      try { if (file.isSymlink()) return null; } catch (_) {}
      try {
        file.normalize();
        const normalized = file.path.replace(/\//g, "\\").toLowerCase();
        if (!normalized.startsWith(base + "\\")) return null;
      } catch (_) {
        return null;
      }
      if (wantDir) {
        if (!file.isDirectory()) return null;
      } else {
        if (!file.isFile()) return null;
        if (!file.path.toLowerCase().endsWith(".xpi")) return null;
      }
      return file.path;
    } catch (_) {
      return null;
    }
  }

  async function findBackend() {
    const cfg = configuredBackend();
    if (!cfg) return null;
    const deadline = Date.now() + 15000;
    let announced = false;
    while (Date.now() < deadline) {
      try {
        if (!announced && cfg.state.ready) {
          announced = true;
          await cfg.state.ready;
        }
        const port = cfg.state.port;
        if (!port || !cfg.state.token) {
          await new Promise(function (resolve) { setTimeout(resolve, 150); });
          continue;
        }
        const base = "http://127.0.0.1:" + String(port);
        const controller = new AbortController();
        const timer = setTimeout(function () { controller.abort(); }, 1200);
        try {
          const response = await fetch(base + "/health", {
            cache: "no-store",
            signal: controller.signal,
            headers: { "X-Amis-Token": String(cfg.state.token) },
          });
          if (response.ok) {
            const data = await response.json();
            if (data && data.ok && data.service === "amis-backend") {
              return { base, token: String(cfg.state.token) };
            }
          }
        } finally {
          clearTimeout(timer);
        }
      } catch (_) {}
      await new Promise(function (resolve) { setTimeout(resolve, 150); });
    }
    return null;
  }

  async function api(path, options) {
    const info = backend ? { base: backend, token: backendToken } : (await backendCheck);
    if (!info || !info.base) throw new Error("Rust backend is not running");
    const opts = Object.assign({}, options || {});
    const headers = new Headers(opts.headers || {});
    if (info.token) headers.set("X-Amis-Token", info.token);
    opts.headers = headers;
    const response = await fetch(info.base + path, opts);
    const data = await response.json().catch(function () { return {}; });
    if (!response.ok) throw new Error(data.error || "HTTP " + response.status);
    return data;
  }

  function updateBackendNote() {
    if (!backendNote) return;
    if (backend) {
      backendNote.textContent =
        "Rust-бэкенд подключён (" + backend.replace("http://", "") +
        "): каталог, XPI, проверка и очередь модерации.";
    } else {
      backendNote.textContent =
        "Rust-бэкенд не запущен: каталог Mozilla работает напрямую, а установка " +
        "из файла и отправка в магазин доступны только через бэкенд.";
    }
  }

  function esc(value) {
    return String(value == null ? "" : value).replace(/[&<>"']/g, function (ch) {
      return {
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        '"': "&quot;",
        "'": "&#39;",
      }[ch];
    });
  }

  function hash(text) {
    let h = 0;
    const s = String(text);
    for (let i = 0; i < s.length; i++) {
      h = (h * 31 + s.charCodeAt(i)) | 0;
    }
    return Math.abs(h);
  }

  function initial(name) {
    const trimmed = String(name || "?").trim();
    return trimmed ? trimmed.charAt(0).toUpperCase() : "?";
  }

  function formatRating(rating) {
    if (rating == null || !isFinite(rating)) return "—";
    return Number(rating).toFixed(1).replace(".", ",");
  }

  function formatUsers(users) {
    const u = Number(users) || 0;
    if (u >= 1000000) return (u / 1000000).toFixed(1).replace(".", ",") + " млн";
    if (u >= 1000) return Math.round(u / 1000) + " тыс";
    return String(u);
  }

  function installUrl(slug) {
    return XPI_BASE + encodeURIComponent(slug) + "/latest.xpi";
  }

  function normalize(addon) {
    return {
      slug: String(addon.slug || ""),
      name: String(addon.name || addon.slug || "Без названия"),
      summary: String(addon.summary || "Без описания."),
      author: String(addon.author || "Mozilla Add-ons"),
      rating: addon.rating == null || !isFinite(addon.rating) ? null : Number(addon.rating),
      users: Number(addon.users) || 0,
      tags: Array.isArray(addon.tags) ? addon.tags : [],
    };
  }

  function card(addon) {
    const tile = "tile-" + (hash(addon.slug) % 6);
    const tags = Array.isArray(addon.tags) ? addon.tags.join(" ") : "";
    return (
      '<article class="card" data-tags="' + esc(tags) + '">' +
        '<div class="card-top">' +
          '<div class="tile ' + tile + '">' + esc(initial(addon.name)) + "</div>" +
          '<div class="card-head">' +
            '<div class="name" title="' + esc(addon.name) + '">' + esc(addon.name) + "</div>" +
            '<div class="author">' + esc(addon.author || "Mozilla Add-ons") + "</div>" +
          "</div>" +
        "</div>" +
        '<p class="summary">' + esc(addon.summary || "Без описания.") + "</p>" +
        '<div class="meta">' +
          "<span>★ <b>" + esc(formatRating(addon.rating)) + "</b></span>" +
          "<span>👥 <b>" + esc(formatUsers(addon.users)) + "</b></span>" +
        "</div>" +
        '<a class="install" href="#" role="button" data-slug="' + esc(addon.slug) + '">Установить</a>' +
      "</article>"
    );
  }

  function setStatus(text) {
    if (statusEl) statusEl.textContent = text;
  }

  function setCount(items) {
    if (!countEl) return;
    const n = items.length;
    const word = n % 10 === 1 && n % 100 !== 11 ? "расширение"
      : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 10 || n % 100 >= 20) ? "расширения"
      : "расширений";
    countEl.textContent = n + " " + word;
  }

  function render(items, message) {
    rendered = true;
    setStatus(message);
    setCount(items);
    if (!items.length) {
      grid.innerHTML = '<div class="empty">Ничего не найдено.<br>Попробуйте другой запрос или категорию.</div>';
      return;
    }
    grid.innerHTML = items.map(card).join("");
  }

  function byUsers(a, b) {
    return (b.users || 0) - (a.users || 0);
  }

  function localFilter(query, tag) {
    const q = String(query || "").toLowerCase().trim();
    return CATALOG.filter(function (addon) {
      const tagOk = tag === "all" || (addon.tags || []).indexOf(tag) !== -1;
      if (!tagOk) return false;
      if (!q) return true;
      const haystack = (addon.name + " " + addon.summary + " " + addon.author).toLowerCase();
      return haystack.indexOf(q) !== -1;
    }).sort(byUsers);
  }

  function renderLocal(query, tag) {
    const items = localFilter(query, tag);
    const isSearch = String(query || "").trim().length > 0;
    render(items, isSearch ? "Совпадения в каталоге Amis Store" : "Популярные расширения");
  }

  function pickLocalized(value) {
    if (!value) return "";
    if (typeof value === "string") return value;
    return value.ru || value["en-US"] || Object.values(value)[0] || "";
  }

  function fromApi(addon) {
    return {
      slug: addon.slug,
      name: pickLocalized(addon.name),
      summary: pickLocalized(addon.summary),
      author: addon.authors && addon.authors[0] ? addon.authors[0].name : "Mozilla Add-ons",
      rating: addon.ratings && addon.ratings.average ? Math.round(addon.ratings.average * 10) / 10 : null,
      users: addon.average_daily_users || addon.weekly_downloads || 0,
      tags: [],
    };
  }

  async function liveSearchDirect(query, seq) {
    try {
      const params = new URLSearchParams({
        q: query,
        type: "extension",
        page_size: "36",
        sort: "users",
        lang: "ru",
      });
      const response = await fetch(API + "?" + params.toString(), { credentials: "omit" });
      if (!response.ok) throw new Error("HTTP " + response.status);
      const data = await response.json();
      if (seq !== requestSeq) return;
      const items = (data.results || [])
        .map(fromApi)
        .filter(function (addon) { return addon.slug && addon.name; })
        .sort(byUsers);
      if (!items.length) {
        render([], "В каталоге Mozilla ничего не найдено по запросу «" + query + "»");
      } else {
        render(items, "Результаты поиска по каталогу Mozilla");
      }
    } catch (error) {
      if (seq !== requestSeq) return;
      setStatus("Каталог Mozilla недоступен — показаны совпадения в Amis Store");
    }
  }

  async function liveSearch(query) {
    const seq = ++requestSeq;
    if (backend) {
      try {
        const data = await api(
          "/catalog?q=" + encodeURIComponent(query) +
          "&tag=" + encodeURIComponent(activeTag)
        );
        if (seq !== requestSeq) return;
        const items = (data.items || []).map(normalize);
        if (!items.length) {
          render([], "Ничего не найдено по запросу «" + query + "»");
        } else {
          render(items, data.cached
            ? "Кэш Rust-бэкенда: результаты Mozilla"
            : "Rust-бэкенд: результаты Mozilla");
        }
        return;
      } catch (error) {
        // Backend failed mid-flight: keep the direct AMO path below.
      }
    }
    await liveSearchDirect(query, seq);
  }

  function onInput() {
    const query = input.value.trim();
    requestSeq++;
    clearTimeout(searchTimer);
    if (!query) {
      renderLocal("", activeTag);
      return;
    }
    renderLocal(query, activeTag);
    if (query.length >= 2) {
      searchTimer = setTimeout(function () { liveSearch(query); }, 400);
    }
  }

  chips.addEventListener("click", function (event) {
    const chip = event.target.closest(".chip");
    if (!chip) return;
    activeTag = chip.getAttribute("data-tag") || "all";
    chips.querySelectorAll(".chip").forEach(function (other) {
      other.classList.toggle("active", other === chip);
    });
    input.value = "";
    requestSeq++;
    clearTimeout(searchTimer);
    renderLocal("", activeTag);
  });

  input.addEventListener("input", onInput);

  // --- install ---
  function localFile(path) {
    if (typeof Cc !== "undefined" && typeof Ci !== "undefined") {
      const file = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
      file.initWithPath(path);
      return file;
    }
    const { FileUtils } = ChromeUtils.importESModule("resource://gre/modules/FileUtils.sys.mjs");
    return new FileUtils.File(path);
  }

  function addonManager() {
    return ChromeUtils.importESModule("resource://gre/modules/AddonManager.sys.mjs").AddonManager;
  }

  function runInstall(install) {
    return new Promise(function (resolve, reject) {
      install.addListener({
        onInstallEnded: function () { resolve(install); },
        onInstallFailed: function () {
          const detail = install.errorMessage ||
            (install.error != null ? "код " + install.error : "");
          reject(new Error("установка не удалась" + (detail ? ": " + detail : "")));
        },
        onInstallCancelled: function () { reject(new Error("установка отменена")); },
      });
      install.install();
    });
  }

  async function installXpi(path, _name, _button) {
    const safe = resolveBackendPath(path, false, "store_xpi") || resolveBackendPath(path, false, "custom_xpi");
    if (!safe) throw new Error("Unsafe or missing XPI path");
    const file = localFile(safe);
    if (!file.exists()) throw new Error("XPI not found");
    const AddonManager = addonManager();
    const install = await AddonManager.getInstallForFile(file, "application/x-xpinstall");
    return runInstall(install);
  }

  async function installRemote(url) {
    const AddonManager = addonManager();
    const install = await AddonManager.getInstallForURL(url, {
      hash: null,
      name: "Amis Store",
      icon: null,
      version: null,
      type: "extension",
    });
    return runInstall(install);
  }

  async function installTemporary(dir) {
    const safe = resolveBackendPath(dir, true, "custom_dir");
    if (!safe) throw new Error("Unsafe or missing extension dir");
    const AddonManager = addonManager();
    const file = localFile(safe);
    return AddonManager.installTemporaryAddon(file);
  }

  async function installFromStore(slug, button) {
    if (button.dataset.busy) return;
    button.dataset.busy = "loading";
    const old = button.textContent;
    button.textContent = "Скачивание...";
    try {
      await backendCheck;
      let file = null;
      if (backend) {
        try {
          const info = await api("/download", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ slug: slug }),
          });
          file = info.file;
          const name = info.manifest && info.manifest.name ? info.manifest.name : slug;
          const version = info.manifest && info.manifest.version ? " " + info.manifest.version : "";
          setStatus("Rust проверил XPI: " + name + version);
        } catch (backendError) {
          setStatus("Бэкенд не подготовил XPI — ставлю напрямую с addons.mozilla.org");
        }
      }
      button.textContent = "Установка...";
      if (file) {
        await installXpi(file);
      }
      else await installRemote(installUrl(slug));
      button.dataset.busy = "done";
      button.textContent = "Установлено";
      setStatus("Расширение установлено");
    } catch (error) {
      delete button.dataset.busy;
      button.textContent = old;
      setStatus("Не удалось установить: " + (error && error.message ? error.message : error));
    }
  }

  grid.addEventListener("click", function (event) {
    const button = event.target.closest(".install");
    if (!button) return;
    event.preventDefault();
    if (button.dataset.busy) return;
    const slug = button.getAttribute("data-slug");
    if (slug) installFromStore(slug, button);
  });

  // --- add-extension dialog ---
  function setNote(element, text, kind) {
    if (!element) return;
    element.textContent = text || "";
    element.className = "status-note" + (kind ? " " + kind : "");
  }

  function openModal() {
    if (!modal) return;
    modal.hidden = false;
    updateBackendNote();
    if (manifestInput) manifestInput.focus();
  }

  function closeModal() {
    if (modal) modal.hidden = true;
  }

  function setMode(mode) {
    if (!modeSwitch) return;
    modeSwitch.querySelectorAll("button[data-mode]").forEach(function (button) {
      button.classList.toggle("active", button.getAttribute("data-mode") === mode);
    });
    if (selfSection) selfSection.hidden = mode !== "self";
    if (storeSection) storeSection.hidden = mode !== "store";
  }

  document.getElementById("add-extension").addEventListener("click", openModal);
  document.getElementById("modal-close").addEventListener("click", closeModal);
  modal.addEventListener("click", function (event) {
    if (event.target === modal) closeModal();
  });
  document.addEventListener("keydown", function (event) {
    if (event.key === "Escape" && !modal.hidden) closeModal();
  });
  modeSwitch.addEventListener("click", function (event) {
    const button = event.target.closest("button[data-mode]");
    if (button) setMode(button.getAttribute("data-mode"));
  });

  installSelfButton.addEventListener("click", async function () {
    const text = manifestInput.value.trim();
    if (!text) {
      setNote(selfStatusEl, "Вставьте manifest.json", "err");
      return;
    }
    try {
      JSON.parse(text);
    } catch (error) {
      setNote(selfStatusEl, "Это не валидный JSON: " + error.message, "err");
      return;
    }
    installSelfButton.disabled = true;
    setNote(selfStatusEl, "Собираю XPI...");
    try {
      const info = await api("/custom", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ manifest: text }),
      });
      setNote(selfStatusEl, "Устанавливаю...");
      try {
        await installXpi(info.xpi_file);
        setNote(selfStatusEl, "Установлено: " + info.name + " навсегда", "ok");
      } catch (permanentError) {
        setNote(selfStatusEl, "Пробую временную установку...");
        const ok = Services.prompt.confirm(
          window,
          "Amis — неподписанное расширение",
          "Установить расширение временно? Оно не подписано Mozilla и получит " +
          "доступ к страницам и данным браузера. Установка действует до перезапуска."
        );
        if (!ok) throw new Error("установка отменена");
        await installTemporary(info.dir_name);
        setNote(
          selfStatusEl,
          "Установлено временно (до перезапуска): " + info.name +
          ". Для постоянной установки нужно разрешить неподписанные XPI.",
          "ok"
        );
      }
    } catch (error) {
      setNote(selfStatusEl, "Ошибка: " + (error && error.message ? error.message : error), "err");
    } finally {
      installSelfButton.disabled = false;
    }
  });

  function readFileBase64(file) {
    return new Promise(function (resolve, reject) {
      const reader = new FileReader();
      reader.onload = function () {
        const result = String(reader.result || "");
        const comma = result.indexOf(",");
        resolve(comma === -1 ? result : result.slice(comma + 1));
      };
      reader.onerror = function () {
        reject(reader.error || new Error("не удалось прочитать файл"));
      };
      reader.readAsDataURL(file);
    });
  }

  submitStoreButton.addEventListener("click", async function () {
    const file = storeFileInput.files && storeFileInput.files[0];
    const name = storeNameInput.value.trim();
    const description = storeDescInput.value.trim();
    if (!file) {
      setNote(storeStatusEl, "Выберите файл .xpi или .zip", "err");
      return;
    }
    if (!name) {
      setNote(storeStatusEl, "Укажите название", "err");
      return;
    }
    if (description.length < 10) {
      setNote(storeStatusEl, "Описание — не короче 10 символов", "err");
      return;
    }
    if (file.size > 64 * 1024 * 1024) {
      setNote(storeStatusEl, "Файл больше 64 МБ", "err");
      return;
    }
    submitStoreButton.disabled = true;
    setNote(storeStatusEl, "Читаю файл...");
    try {
      const dataBase64 = await readFileBase64(file);
      setNote(storeStatusEl, "Отправляю на проверку...");
      const info = await api("/moderation", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          name: name,
          description: description,
          filename: file.name,
          data_base64: dataBase64,
        }),
      });
      let text = "Заявка " + info.id + " в очереди модерации";
      if (info.remote && info.remote.ok) text += " · сервер модерации принял";
      else if (info.remote && info.remote.error) text += " · сервер недоступен, сохранено локально";
      setNote(storeStatusEl, text, "ok");
    } catch (error) {
      setNote(storeStatusEl, "Ошибка: " + (error && error.message ? error.message : error), "err");
    } finally {
      submitStoreButton.disabled = false;
    }
  });

  function start() {
    if (rendered) return;
    rendered = true;
    renderLocal("", activeTag);
    backendCheck.then(function (base) {
      updateBackendNote();
      if (!base) return;
      api("/catalog").then(function (data) {
        if (!data || !Array.isArray(data.items) || !data.items.length) return;
        render(data.items.map(normalize), "Каталог Amis + Rust-бэкенд");
      }).catch(function () {
        // Keep the local catalog.
      });
    });
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start, { once: true });
  } else {
    start();
  }
})();
