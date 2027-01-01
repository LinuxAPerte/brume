// What an extension asks for and that Brume keeps for itself: the engine never gives it, because it is no longer in the
// manifest. Without these answers, the first call would stop all the background code. They say no, as the engine does when the
// user refuses. A file to save is not refused: it goes through a page, and so through the checks of Brume.
(() => {
  if (!globalThis.chrome?.runtime?.id) return;
  const { runtime, tabs, permissions, sidePanel } = chrome;
  const isPage = Boolean(self.document);
  const REFUSED = "Brume does not give this to extensions.";
  const own = (path) => new URL(path, `chrome-extension://${runtime.id}/`).href;

  /** Runs what waits for an answer while `runtime.lastError` tells this. */
  function withError(message, call) {
    const known = Object.getOwnPropertyDescriptor(runtime, "lastError");
    Object.defineProperty(runtime, "lastError", { configurable: true, get: () => ({ message }) });
    try {
      call();
    } finally {
      if (known) Object.defineProperty(runtime, "lastError", known);
      else delete runtime.lastError;
    }
  }

  const refuse = (parts, message = REFUSED) => {
    const done = parts.at(-1);
    if (typeof done !== "function") return Promise.reject(new Error(message));
    setTimeout(() => withError(message, done));
  };
  const answer = (promise, done) => (typeof done === "function" ? void promise.then(done) : promise);

  function event() {
    const listeners = new Set();
    return {
      addListener: (listener) => listeners.add(listener),
      removeListener: (listener) => listeners.delete(listener),
      hasListener: (listener) => listeners.has(listener),
      hasListeners: () => listeners.size > 0,
      tell: (...details) => listeners.forEach((listener) => listener(...details)),
    };
  }

  /** Any part of it can be called or looked into: `privacy.network.networkPredictionEnabled.set` as well as `browsingData.remove`. */
  function standIn(known = {}) {
    return new Proxy(() => {}, {
      get(_, name) {
        // It is not a promise, and has no text.
        if (typeof name === "symbol" || name === "then") return undefined;
        if (!(name in known)) known[name] = /^on[A-Z]/.test(name) ? event() : name === "get" ? unchanged : standIn();
        return known[name];
      },
      has: () => true,
      set: (_, name, value) => ((known[name] = value), true),
      apply: (_, self, parts) => refuse(parts),
    });
  }
  const unchanged = (details, done) => answer(Promise.resolve({ levelOfControl: "not_controllable" }), done);

  for (const name of ["browsingData", "contentSettings", "desktopCapture", "pageCapture", "privacy", "tabCapture"]) chrome[name] ??= standIn();
  // The engine always gives a part of it, with what the extension may do to itself.
  const { management } = chrome;
  if (management && !management.getAll) {
    management.getAll = (done) => answer(management.getSelf().then((itself) => [itself]), done);
    management.setEnabled = (...parts) => refuse(parts);
    for (const name of ["onInstalled", "onUninstalled", "onEnabled", "onDisabled"]) management[name] ??= event();
  }

  const NO_PROGRAM = "Specified native messaging host not found.";
  runtime.sendNativeMessage = (...parts) => refuse(parts, NO_PROGRAM);
  runtime.connectNative = (name) => {
    const port = { name, onMessage: event(), onDisconnect: event(), postMessage() {}, disconnect() {} };
    setTimeout(() => withError(NO_PROGRAM, () => port.onDisconnect.tell(port)));
    return port;
  };

  // What the user was not asked about when the extension was added is a question that they answered with no.
  if (permissions) {
    for (const name of ["request", "contains"]) {
      const real = permissions[name].bind(permissions);
      permissions[name] = (wanted, done) => {
        const left = (wanted?.permissions ?? []).filter((permission) => permission !== "downloads");
        const isGiven = left.length === 0 && !wanted?.origins?.length;
        return answer(isGiven ? Promise.resolve(true) : real({ ...wanted, permissions: left }).catch(() => false), done);
      };
    }
  }

  // The panel at the side of the window opens in a tab.
  let panel = runtime.getManifest().side_panel?.default_path;
  let opensPanel = false;
  if (sidePanel && tabs) {
    const { setOptions, setPanelBehavior } = sidePanel;
    sidePanel.setOptions = (options, done) => ((panel = options?.path ?? panel), setOptions.call(sidePanel, options, done));
    sidePanel.setPanelBehavior = (behaviour, done) => {
      opensPanel = behaviour?.openPanelOnActionClick ?? opensPanel;
      return setPanelBehavior.call(sidePanel, behaviour, done);
    };
    sidePanel.open = (_, done) => (panel ? answer(tabs.create({ url: own(panel) }).then(() => {}), done) : refuse([done]));
  }

  const HELPER = "/brume-page.html";
  const channel = new BroadcastChannel("brume-files");
  const files = new Map();
  let last = 0;

  /** The name that the user will see, without the folders that the extension wanted. */
  async function save({ url, filename }) {
    const isHere = /^(blob|data):/.test(url);
    const found = isHere ? null : await fetch(url, { credentials: "include" });
    if (found && !found.ok) throw new Error(`NETWORK_FAILED ${found.status}`);
    const link = document.createElement("a");
    link.href = isHere ? url : URL.createObjectURL(await found.blob());
    link.download = (filename || (isHere ? "" : decodeURIComponent(new URL(url).pathname))).split(/[\\/]/).pop();
    link.click();
  }

  if (!chrome.downloads && tabs) {
    const onChanged = event();
    const onCreated = event();
    const end = (id, isSaved) => {
      const { url, filename } = files.get(id) ?? {};
      const state = isSaved ? "complete" : "interrupted";
      files.set(id, { id, url, filename: filename ?? "", state, exists: isSaved });
      onChanged.tell({ id, state: { previous: "in_progress", current: state } });
    };
    const download = async (file) => {
      last += 1;
      const id = last;
      files.set(id, file);
      onCreated.tell({ id, url: file.url, filename: file.filename ?? "", state: "in_progress" });
      if (isPage) save(file).then(() => setTimeout(end, 500, id, true), () => end(id, false));
      else await tabs.create({ url: `${own(HELPER)}#${id}`, active: false });
      return id;
    };
    if (!isPage) {
      channel.onmessage = ({ data: { ready, id, isSaved } }) => {
        const { url, filename } = files.get(ready) ?? {};
        if (ready && url) channel.postMessage({ save: { id: ready, url, filename } });
        else if (id) end(id, isSaved);
      };
    }
    const nothing = (...parts) => answer(Promise.resolve(), parts.at(-1));
    chrome.downloads = standIn({
      onChanged,
      onCreated,
      download: (file, done) => answer(download(file), done),
      search: ({ id } = {}, done) => answer(Promise.resolve([...files.values()].filter((file) => file.state && (id ?? file.id) === file.id)), done),
      ...Object.fromEntries(["cancel", "erase", "pause", "resume", "open", "show", "showDefaultFolder", "setShelfEnabled", "setUiOptions"].map((name) => [name, nothing])),
    });
  }

  // The button of an extension without a small window: Brume opens this page, which wakes the background code.
  const { onClicked } = chrome.action ?? {};
  if (!isPage && onClicked) {
    const listeners = event();
    for (const name of ["addListener", "removeListener", "hasListener", "hasListeners"]) onClicked[name] = listeners[name];
    self.addEventListener("message", (message) => {
      const { clicked } = message.data ?? {};
      if (!clicked) return;
      message.stopImmediatePropagation();
      message.ports[0].postMessage(listeners.hasListeners() || opensPanel);
      if (opensPanel) sidePanel.open({}, () => {});
      else listeners.tell(clicked);
    });
  }

  // The engine gives the same functions under a second name, and many extensions only know this one.
  const { browser } = globalThis;
  if (browser) for (const name of Object.keys(chrome)) browser[name] ??= chrome[name];

  if (!isPage || location.pathname !== HELPER) return;
  const wanted = Number(location.hash.slice(1));
  const leave = () => tabs.getCurrent().then((tab) => tab && tabs.remove(tab.id));

  async function press() {
    const tab = typeof self.brumeTab === "number" ? await tabs.get(self.brumeTab).catch(() => null) : null;
    const popup = await chrome.action.getPopup({ tabId: tab?.id });
    if (popup) return location.replace(popup);
    const manifest = runtime.getManifest();
    const options = manifest.options_ui?.page ?? manifest.options_page;
    if (!manifest.background) return options ? runtime.openOptionsPage().then(() => self.close()) : self.close();
    const { active } = await navigator.serviceWorker.ready;
    const { port1, port2 } = new MessageChannel();
    const isHeard = new Promise((done) => (port1.onmessage = ({ data }) => done(data)));
    const nowhere = { id: -1, index: 0, windowId: -1, active: true, url: "chrome://newtab/", title: "" };
    active.postMessage({ clicked: tab ?? nowhere }, [port2]);
    if (!(await isHeard) && options) await runtime.openOptionsPage();
    self.close();
  }

  if (!wanted) return void press();
  channel.onmessage = async ({ data }) => {
    if (data.save?.id !== wanted) return;
    channel.onmessage = null;
    const isSaved = await save(data.save).then(() => true, () => false);
    // The engine still has to take what was made here.
    setTimeout(() => (channel.postMessage({ id: wanted, isSaved }), leave()), 1500);
  };
  channel.postMessage({ ready: wanted });
})();
