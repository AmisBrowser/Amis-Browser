// Amis Browser shell logic.
// Owns the horizontal tab strip and the omnibox.
// The clean-URL rules mirror the Rust crate `crates/url-engine`; this JS is a
// temporary bridge until the Rust core is exposed to the shell.

"use strict";

const contentArea = document.getElementById("content-area");
const tabstrip = document.getElementById("tabstrip");
const newTabButton = document.getElementById("new-tab");
const urlbar = document.getElementById("urlbar-input");
const backButton = document.getElementById("back");
const forwardButton = document.getElementById("forward");
const reloadButton = document.getElementById("reload");
const storeButton = document.getElementById("store-button");
const STORE_URL = "chrome://amis/content/store.html";

let tabs = [];
let activeTab = null;

function looksLikeUrl(input) {
  try {
    const url = new URL(input);
    return (
      url.protocol === "http:" ||
      url.protocol === "https:" ||
      url.protocol === "file:" ||
      url.protocol === "about:"
    );
  } catch {
    // fall through to host-like forms
  }
  if (input.startsWith("//")) return true;
  if (/^localhost(:\d+)?([/?#].*)?$/.test(input)) return true;
  return /^[a-z0-9-]+(\.[a-z0-9-]+)+(\:\d+)?([/?#].*)?$/i.test(input);
}

// Keep the same redirect-unwrapping rule as the Rust core: a pasted Google or
// Facebook wrapper must not become the page that actually opens.
function unwrapRedirect(url) {
  let parsed;
  try {
    parsed = new URL(url);
  } catch {
    return url;
  }
  const host = parsed.hostname.toLowerCase();
  const path = parsed.pathname.toLowerCase();
  let param = null;
  if (host.includes("google.") && path === "/url") param = "q";
  else if (host.endsWith("facebook.com") && path === "/l.php") param = "u";
  else if (host.endsWith("duckduckgo.com") && path === "/l/") param = "uddg";
  else if (host.endsWith("youtube.com") && path === "/redirect") param = "q";
  if (!param) return url;
  const target = parsed.searchParams.get(param);
  return target && /^https?:\/\//i.test(target) ? target : url;
}

// cleanMode = Ctrl+Shift+Enter: only real URLs, never a search.
function resolveInput(raw, cleanMode) {
  const input = raw.trim();
  if (!input) return null;
  if (looksLikeUrl(input)) {
    let url;
    if (/^(https?|file|about):/i.test(input)) url = input;
    else if (input.startsWith("//")) url = "https:" + input;
    else if (/^localhost/i.test(input)) url = "http://" + input;
    else url = "https://" + input;
    return unwrapRedirect(url);
  }
  if (cleanMode) return null;
  return "https://www.google.com/search?q=" + encodeURIComponent(input);
}

function setTabTitle(tab, title) {
  tab.title = title;
  tab.label.textContent = title;
  tab.element.setAttribute("title", title);
  if (tab === activeTab) {
    document.title = title ? `${title} — Amis Browser` : "Amis Browser";
  }
}

function updateNavButtons() {
  const browser = activeTab?.browser;
  // canGoBack / canGoForward are getters on MozBrowser, not methods.
  // They throw until the browser's webNavigation has been initialized, which
  // happens asynchronously after the element is inserted into the document.
  // Treat "not ready yet" as "nothing to go back/forward to".
  let canGoBack = false;
  let canGoForward = false;
  try {
    if (browser) canGoBack = !!browser.canGoBack;
  } catch (_) {}
  try {
    if (browser) canGoForward = !!browser.canGoForward;
  } catch (_) {}
  backButton.disabled = !canGoBack;
  forwardButton.disabled = !canGoForward;
}

function isAllowedContentURL(url) {
  try {
    const uri = Services.io.newURI(url);
    const scheme = (uri.scheme || "").toLowerCase();
    if (scheme === "http" || scheme === "https") return true;
    if (scheme === "about") return uri.spec === "about:blank";
    return false;
  } catch (_) {
    return false;
  }
}

function navigateFromUI(browser, url) {
  try {
    browser.fixupAndLoadURIString(url, {
      triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal(),
    });
  } catch (error) {
    console.error("Amis: cannot load", url, error);
  }
}

function navigateFromContent(browser, url, principal) {
  if (!isAllowedContentURL(url)) {
    console.warn("Amis: blocked content navigation to disallowed URL", url);
    return false;
  }
  try {
    browser.fixupAndLoadURIString(url, {
      triggeringPrincipal: principal || Services.scriptSecurityManager.getNullPrincipal({}),
    });
    return true;
  } catch (error) {
    console.error("Amis: cannot load", url, error);
    return false;
  }
}

function makeProgressListener(tab) {
  return {
    QueryInterface: ChromeUtils.generateQI([
      "nsIWebProgressListener",
      "nsISupportsWeakReference",
    ]),

    onLocationChange(webProgress, request, uri) {
      if (!webProgress.isTopLevel || !uri) return;
      tab.url = uri.spec;
      if (tab === activeTab) {
        urlbar.value = uri.spec;
        updateNavButtons();
      }
    },

    onStateChange(webProgress, request, stateFlags) {
      const isDocument =
        (stateFlags & Ci.nsIWebProgressListener.STATE_IS_DOCUMENT) !== 0;
      const stopped = (stateFlags & Ci.nsIWebProgressListener.STATE_STOP) !== 0;
      if (!isDocument || !stopped) return;
      if (tab === activeTab) {
        updateNavButtons();
        const title = tab.browser.contentTitle;
        if (title) setTabTitle(tab, title);
      }
    },
  };
}

function createTab(url = "about:blank", title = "Новая вкладка", inProcess = false, nav = { fromContent: false, principal: null }) {
  const browser = document.createXULElement("browser");
  browser.setAttribute("type", "content");
  browser.setAttribute("message", "true");
  browser.setAttribute("messagemanagergroup", "browsers");
  browser.setAttribute("maychangeremoteness", "true");
  browser.setAttribute("autoscroll", "true");
  // Web pages run out of process (remote), so a slow or crashed page cannot
  // freeze the UI. chrome:// pages (the extension store) need the parent
  // process; callers opt out of remote content with inProcess=true.
  browser.setAttribute("remote", inProcess ? "false" : "true");
  browser.hidden = true;
  contentArea.appendChild(browser);

  const element = document.createElement("div");
  element.className = "tab";

  const label = document.createElement("span");
  label.className = "title";
  label.textContent = title;

  const close = document.createElement("button");
  close.className = "close";
  close.textContent = "×";
  close.title = "Закрыть";

  element.append(label, close);

  const tab = { browser, element, label, title, url };

  element.addEventListener("click", (event) => {
    if (event.target === close) {
      closeTab(tab);
      return;
    }
    activateTab(tab);
  });

  browser.addEventListener("DOMTitleChanged", () => {
    const newTitle = browser.contentTitle;
    if (newTitle) setTabTitle(tab, newTitle);
  });

  tabstrip.insertBefore(element, newTabButton);
  tabs.push(tab);
  activateTab(tab);

  // Both webNavigation and webProgress are created asynchronously by the
  // <browser> custom element. Navigating before they exist throws inside
  // browser-custom-element.mjs, so wait for the element to be ready.
  const startWhenReady = (attempt = 0) => {
    try {
      if (browser.webNavigation && browser.webProgress) {
        const progress = makeProgressListener(tab);
        try {
          browser.webProgress.addProgressListener(
            progress,
            Ci.nsIWebProgress.NOTIFY_LOCATION |
              Ci.nsIWebProgress.NOTIFY_STATE_DOCUMENT
          );
        } catch (error) {
          console.error("Amis: cannot attach progress listener", error);
        }
        if (url && url !== "about:blank") {
          if (nav && nav.fromContent) {
            navigateFromContent(browser, url, nav.principal || null);
          } else {
            navigateFromUI(browser, url);
          }
        }
        return;
      }
    } catch (_) {}
    if (attempt < 100) {
      setTimeout(() => startWhenReady(attempt + 1), 50);
    } else {
      console.error("Amis: browser element did not initialize", url);
    }
  };
  startWhenReady();
  return tab;
}

function activateTab(tab) {
  for (const other of tabs) {
    const active = other === tab;
    other.element.classList.toggle("active", active);
    other.browser.hidden = !active;
  }
  activeTab = tab;
  try {
    urlbar.value = tab.browser.currentURI?.spec || tab.url || "";
  } catch (_) {
    urlbar.value = tab.url || "";
  }
  setTabTitle(tab, tab.title);
  updateNavButtons();
  urlbar.focus();
  urlbar.select();
}

function closeTab(tab) {
  const index = tabs.indexOf(tab);
  if (index === -1) return;
  tabs.splice(index, 1);
  tab.browser.remove();
  tab.element.remove();
  if (activeTab === tab) {
    const next = tabs[Math.min(index, tabs.length - 1)];
    if (next) activateTab(next);
    else createTab();
  }
}

function navigate(url) {
  if (!url || !activeTab) return;
  activeTab.url = url;
  navigateFromUI(activeTab.browser, url);
}

urlbar.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    urlbar.value = activeTab?.browser.currentURI?.spec || "";
    urlbar.select();
    return;
  }
  if (event.key !== "Enter") return;
  event.preventDefault();
  const cleanMode = event.ctrlKey && event.shiftKey;
  const url = resolveInput(urlbar.value, cleanMode);
  if (!url) return; // clean URL mode: not a URL -> do nothing
  navigate(url);
});

newTabButton.addEventListener("click", () => createTab());

storeButton.addEventListener("click", () => {
  const existing = tabs.find((tab) => tab.url === STORE_URL);
  if (existing) {
    activateTab(existing);
    return;
  }
  createTab(STORE_URL, "Магазин расширений", true);
});

// Fullscreen (F11). Kept here rather than inline in browser.xhtml because the
// shell CSP (script-src chrome:) blocks inline scripts.
document.addEventListener("keydown", (event) => {
  if (event.key === "F11") {
    event.preventDefault();
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen().catch(() => {});
    } else {
      document.exitFullscreen().catch(() => {});
    }
    return;
  }
  if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "r") {
    event.preventDefault();
    reloadActiveTab();
    return;
  }
  if (event.key === "F5") {
    event.preventDefault();
    reloadActiveTab();
  }
});

// Mouse side buttons: back/forward like browser history arrows.
window.addEventListener("mouseup", (event) => {
  if (event.button === 3) {
    event.preventDefault();
    try { if (activeTab?.browser?.canGoBack) activeTab.browser.goBack(); } catch (_) {}
  } else if (event.button === 4) {
    event.preventDefault();
    try { if (activeTab?.browser?.canGoForward) activeTab.browser.goForward(); } catch (_) {}
  }
});

function reloadActiveTab() {
  try {
    const browser = activeTab?.browser;
    if (!browser) return;
    const spec = browser.currentURI?.spec || activeTab.url || "";
    if (!spec || spec === "about:blank") return;
    browser.reload();
  } catch (_) {}
}

reloadButton.addEventListener("click", () => {
  reloadActiveTab();
});

backButton.addEventListener("click", () => {
  if (activeTab?.browser.canGoBack) activeTab.browser.goBack();
});

forwardButton.addEventListener("click", () => {
  if (activeTab?.browser.canGoForward) activeTab.browser.goForward();
});

// The store hands signed XPIs to Gecko. Firefox normally draws the install
// permission prompt; our minimal shell has no add-ons UI, so prompt here and
// let the install continue.
const AMIS_AUTO_ACCEPT_INSTALLS = false;

function amisConfirmInstall(text) {
  if (AMIS_AUTO_ACCEPT_INSTALLS) return true;
  return Services.prompt.confirm(window, "Amis Store", text);
}

function amisPermissionLines(permissions) {
  const lines = [];
  try {
    if (Array.isArray(permissions.origins) && permissions.origins.length) {
      const shown = permissions.origins.slice(0, 6).join(", ");
      lines.push("Доступ к сайтам: " + shown + (permissions.origins.length > 6 ? " …" : ""));
    }
    if (Array.isArray(permissions.permissions) && permissions.permissions.length) {
      const shown = permissions.permissions.slice(0, 10).join(", ");
      lines.push("Возможности: " + shown + (permissions.permissions.length > 10 ? " …" : ""));
    }
  } catch (_) {}
  return lines;
}

try {
  const installObserver = {
    observe(subject, topic) {
      try {
        const data = subject.wrappedJSObject || subject;
        if (topic === "webextension-permission-prompt") {
          const info = data.info || data;
          const addon = info.addon || {};
          const name = addon.name || "расширение";
          let text = "Установить расширение «" + name + "»?";
          const lines = amisPermissionLines(info.permissions || {});
          if (lines.length) text += "\n\n" + lines.join("\n");
          if (amisConfirmInstall(text)) info.resolve();
          else info.reject();
          return;
        }
        if (topic === "addon-install-confirmation") {
          const install = (data.installs && data.installs[0]) || data;
          const addon = install.addon || {};
          const name = addon.name || "расширение";
          if (amisConfirmInstall("Установить расширение «" + name + "»?")) install.install();
          else install.cancel();
        }
      } catch (error) {
        try { Components.utils.reportError(error); } catch (_) {}
      }
    },
    QueryInterface: ChromeUtils.generateQI(["nsIObserver"]),
  };
  Services.obs.addObserver(installObserver, "webextension-permission-prompt");
  Services.obs.addObserver(installObserver, "addon-install-confirmation");
  window.addEventListener("unload", () => {
    try { Services.obs.removeObserver(installObserver, "webextension-permission-prompt"); } catch (_) {}
    try { Services.obs.removeObserver(installObserver, "addon-install-confirmation"); } catch (_) {}
  }, { once: true });
} catch (error) {
  try { Components.utils.reportError(error); } catch (_) {}
}

// --- Rust backend (store, XPI, SQLite, adblock) ---------------------------
// Loopback HTTP is the IPC layer: chrome pages can fetch it without native
// manifests, and the backend is kept alive only while the browser is running.
let amisBackendProcess = null;

function amisFindBackendExe() {
  try {
    const appDir = Services.dirsvc.get("CurProcD", Ci.nsIFile);
    const candidates = [];
    const bin = appDir.clone();
    bin.append("bin");
    bin.append("amis-backend.exe");
    candidates.push(bin);
    const nested = appDir.clone();
    nested.append("amis");
    nested.append("bin");
    nested.append("amis-backend.exe");
    candidates.push(nested);
    const flat = appDir.clone();
    flat.append("amis-backend.exe");
    candidates.push(flat);
    try {
      const parent = appDir.parent;
      const parentFlat = parent.clone();
      parentFlat.append("amis-backend.exe");
      candidates.push(parentFlat);
      const parentNested = parent.clone();
      parentNested.append("amis");
      parentNested.append("bin");
      parentNested.append("amis-backend.exe");
      candidates.push(parentNested);
      const parentBin = parent.clone();
      parentBin.append("bin");
      parentBin.append("amis-backend.exe");
      candidates.push(parentBin);
    } catch (_) {}
    return candidates.find((file) => file.exists()) || null;
  } catch (error) {
    console.error("Amis: backend lookup failed", error);
    return null;
  }
}

function amisGenerateToken() {
  try {
    return Services.uuid.generateUUID().toString().replace(/[{}-]/g, "") +
      Services.uuid.generateUUID().toString().replace(/[{}-]/g, "");
  } catch (_) {
    const bytes = new Uint8Array(32);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (value) => value.toString(16).padStart(2, "0")).join("");
  }
}

let amisBackendPortFile = null;

// This minimal Gecko build does not ship IOUtils/OS.File. Use the raw
// streaming components, which are part of XPCOM, to read tiny instance files.
function amisReadTextFile(path) {
  const file = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
  file.initWithPath(path);
  if (!file.exists() || !file.isFile()) return null;
  const stream = Cc["@mozilla.org/network/file-input-stream;1"]
    .createInstance(Ci.nsIFileInputStream);
  const scriptable = Cc["@mozilla.org/scriptableinputstream;1"]
    .createInstance(Ci.nsIScriptableInputStream);
  try {
    stream.init(file, -1, 0, 0);
    scriptable.init(stream);
    return scriptable.read(scriptable.available());
  } finally {
    try { scriptable.close(); } catch (_) {}
    try { stream.close(); } catch (_) {}
  }
}

function amisStartBackend() {
  try {
    const exe = amisFindBackendExe();
    if (!exe) {
      console.warn("Amis: amis-backend.exe not found next to the browser");
      return;
    }
    const profile = Services.dirsvc.get("ProfD", Ci.nsIFile);
    const backendData = profile.clone();
    backendData.append("amis-backend");
    const token = amisGenerateToken();
    const portFile = backendData.clone();
    portFile.append(
      "instance-" + Services.appinfo.processID + "-" +
      Math.floor(Math.random() * 0x100000000).toString(16) + ".port"
    );
    amisBackendPortFile = portFile;
    // Expose only in-memory for chrome pages in this process; never in prefs.
    // The port is filled in after the backend writes its instance file.
    window.__amisBackend = { port: null, token, base: null, ready: null };
    const { Subprocess } = ChromeUtils.importESModule(
      "resource://gre/modules/Subprocess.sys.mjs"
    );
    try { portFile.remove(false); } catch (_) {}
    Subprocess.call({
      command: exe.path,
      arguments: [
        "--data-dir", backendData.path,
        "--parent-pid", String(Services.appinfo.processID),
        "--port", "0",
        "--port-file", portFile.path,
      ],
      environmentAppend: true,
      environment: {
        AMIS_BACKEND_TOKEN: token,
      },
    })
      .then((process) => {
        amisBackendProcess = process;
        console.info("Amis: Rust backend started", exe.path);
      })
      .catch((error) => {
        console.error("Amis: Rust backend failed", error);
      });

    window.__amisBackend.ready = (async () => {
      const deadline = Date.now() + 15000;
      while (Date.now() < deadline) {
        try {
          const text = amisReadTextFile(portFile.path);
          const info = text ? JSON.parse(text) : null;
          const port = Number(info && info.port);
          if (Number.isInteger(port) && port > 0 && port < 65536) {
            window.__amisBackend.port = String(port);
            window.__amisBackend.base = "http://127.0.0.1:" + port;
            return window.__amisBackend;
          }
        } catch (_) {}
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
      throw new Error("backend did not publish a port");
    })().catch((error) => {
      console.error("Amis: backend readiness failed", error);
      return null;
    });
  } catch (error) {
    console.error("Amis: cannot start Rust backend", error);
    window.__amisBackend = { port: null, token: null, base: null, ready: Promise.resolve(null) };
  }
}

window.addEventListener(
  "unload",
  () => {
    try {
      if (amisBackendPortFile) {
        amisBackendPortFile.remove(false);
      }
    } catch (_) {}
    if (!amisBackendProcess) return;
    try {
      amisBackendProcess.kill();
    } catch (_) {}
    amisBackendProcess = null;
  },
  { once: true }
);

// Minimal browserDOMWindow so middle-click / target=_blank links open in our
// tab strip instead of being lost (this shell has no Firefox tabbrowser glue).
function AmisBrowserDOMWindow() {}
AmisBrowserDOMWindow.prototype = {
  QueryInterface: ChromeUtils.generateQI([
    "nsIBrowserDOMWindow",
    "nsISupportsWeakReference",
  ]),

  openURI(...args) {
    try {
      const aURI = args[0];
      const aWhere = args[2];
      const aTriggeringPrincipal = args[4] || null;
      const spec = aURI?.spec || "about:blank";
      const where = aWhere ?? Ci.nsIBrowserDOMWindow.OPEN_NEWTAB;
      if (where === Ci.nsIBrowserDOMWindow.OPEN_CURRENTWINDOW && activeTab?.browser) {
        navigateFromContent(activeTab.browser, spec, aTriggeringPrincipal);
        return activeTab.browser.contentWindow;
      }
      const tab = createTab(spec, "Новая вкладка", false, { fromContent: true, principal: aTriggeringPrincipal || null });
      return tab.browser?.contentWindow || null;
    } catch (e) {
      console.error("Amis: openURI", e);
      return null;
    }
  },

  createContentWindow(...args) {
    try {
      const aURI = args[0];
      const spec = aURI?.spec || "about:blank";
      const principal = args[4] || null;
      // Navigation is performed by Gecko using the provided triggering principal.
      const tab = createTab(spec, "Новая вкладка", false, { fromContent: true, principal });
      return tab.browser?.contentWindow || null;
    } catch (e) {
      console.error("Amis: createContentWindow", e);
      return null;
    }
  },

  openURIInFrame(aOpener, aURI, aParams, aWhere) {
    try {
      const spec = aURI?.spec || aParams?.uri?.spec || "about:blank";
      const where = aWhere ?? aParams?.where ?? Ci.nsIBrowserDOMWindow.OPEN_NEWTAB;
      const principal = aParams?.triggeringPrincipal || null;
      if (where === Ci.nsIBrowserDOMWindow.OPEN_CURRENTWINDOW && activeTab?.browser) {
        navigateFromContent(activeTab.browser, spec, principal);
        return activeTab.browser.contentWindow;
      }
      const tab = createTab(spec, "Новая вкладка", false, { fromContent: true, principal });
      return tab.browser?.contentWindow || null;
    } catch (e) {
      console.error("Amis: openURIInFrame", e);
      throw e;
    }
  },

  canClose() {
    return true;
  },

  get tabCount() {
    return tabs.length;
  },
};

try {
  window.browserDOMWindow = new AmisBrowserDOMWindow();
} catch (e) {
  console.error("Amis: browserDOMWindow init failed", e);
}

// Content frame script for middle-click links and mouse side buttons.
try {
  const mm = window.messageManager;
  mm.loadFrameScript("chrome://amis/content/amis-content.js", true);
  mm.addMessageListener("Amis:MiddleClickLink", (msg) => {
    const href = msg?.data?.href;
    if (href && isAllowedContentURL(href)) createTab(href, "Новая вкладка", false, { fromContent: true, principal: null });
  });
  mm.addMessageListener("Amis:MouseNav", (msg) => {
    const dir = msg?.data?.dir;
    try {
      if (dir === "back" && activeTab?.browser?.canGoBack) activeTab.browser.goBack();
      if (dir === "forward" && activeTab?.browser?.canGoForward) activeTab.browser.goForward();
    } catch (_) {}
  });
} catch (e) {
  console.error("Amis: frame script init failed", e);
}

amisStartBackend();
createTab();



