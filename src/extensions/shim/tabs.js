// The first script of every page of an extension and of its background code. It gives them what the engine only gives with an
// interface of its own. For the engine, the small window of an extension is a tab, and the one that the user looks at: Brume
// writes the number of the real one in `brumeTab`, in this window. It helps an honest extension and stops no other.
"use strict";
(() => {
  if (!globalThis.chrome?.tabs) return;
  const { tabs, windows, runtime } = chrome;
  // Asked once: some extensions give their background code a false document.
  const isPage = Boolean(self.document);
  const channel = new BroadcastChannel("brume");
  const manifest = runtime.getManifest();
  const options = manifest.options_ui?.page ?? manifest.options_page;
  const popup = manifest.action?.default_popup;
  // Not `getURL`: it can answer with an address that changes at each start.
  const own = (path) => new URL(path, `chrome-extension://${runtime.id}/`);
  const isPopup = (address) => Boolean(popup) && new URL(address).pathname === own(popup).pathname;
  /** Tab behind the small window. `null` without a small window, `undefined` until Brume says it. */
  let behind = isPage && (self.top !== self || !isPopup(location.href)) ? null : undefined;
  /** Its page can also be open in a tab, as the options of some extensions. Brume says nothing there: it is waited for once. */
  const silent = new Set();

  if (isPage) {
    // Brume can say it before this script runs.
    if (self.brumeTab !== undefined) behind = self.brumeTab;
    const say = () => channel.postMessage({ behind });
    Object.defineProperty(self, "brumeTab", { configurable: true, get: () => behind ?? null, set: (tab) => { behind = tab; say(); } });
    if (behind !== null) {
      if (behind !== undefined) say();
      channel.onmessage = ({ data }) => data === "who" && typeof behind === "number" && say();
      addEventListener("pagehide", () => channel.postMessage({ behind: undefined }));
    }
  } else {
    channel.onmessage = ({ data }) => {
      if (data === "who") return;
      behind = data.behind;
      if (behind !== undefined) silent.clear();
    };
  }

  async function find() {
    let pages = [];
    if (!isPage) {
      pages = await clients.matchAll({ type: "window", includeUncontrolled: true });
      pages = pages.filter(({ id, url, frameType }) => frameType !== "nested" && isPopup(url) && !silent.has(id));
      if (pages.length === 0) return null;
      if (behind === undefined) channel.postMessage("who");
    }
    for (let tries = 0; behind === undefined && tries < 40; tries += 1) await new Promise((done) => setTimeout(done, 25));
    if (behind === undefined && isPage) behind = null;
    if (behind === undefined) pages.forEach(({ id }) => silent.add(id));
    return typeof behind === "number" ? get(behind).catch(() => null) : null;
  }
  const answer = (promise, done) => (typeof done === "function" ? void promise.then(done) : promise);

  const [query, get] = [tabs.query.bind(tabs), tabs.get.bind(tabs)];
  /** The one that the user looks at. Before their first click in a page, the engine names one that they never see. */
  async function front() {
    const known = (await find()) ?? (await query({ active: true, lastFocusedWindow: true }))[0];
    if (known && isTab(known)) return known;
    const shown = (await query({})).filter(isTab);
    return shown.sort((one, other) => (other.lastAccessed ?? 0) - (one.lastAccessed ?? 0))[0];
  }
  /** Neither the page of the blocker, nor the one that waits for the next tab, nor what Brume opens for this extension. */
  function isTab({ url }) {
    if (!url) return url !== "";
    if (!url.startsWith("chrome-extension:")) return url !== "about:blank";
    return url.startsWith(own("").href) && new URL(url).pathname !== "/brume-page.html" && !(typeof behind === "number" && isPopup(url));
  }
  /** For the engine, each page of Brume is alone in its window. For an extension, they are the tabs of one window. */
  function seen(tab, first) {
    const isFront = tab.id === first?.id;
    return { ...tab, active: isFront, highlighted: isFront, windowId: first?.windowId ?? tab.windowId };
  }
  tabs.get = (id, done) => answer(Promise.all([get(id), front()]).then(([tab, first]) => seen(tab, first)), done);
  async function ask({ active, index, currentWindow, lastFocusedWindow, windowId, windowType = "normal", ...others }) {
    if (currentWindow === false || lastFocusedWindow === false || windowType !== "normal") return [];
    const [first, all, wanted] = [await front(), await query({}), await query(others)];
    const ids = new Set(wanted.map(({ id }) => id));
    const shown = all.filter(isTab).map((tab, place) => ({ ...seen(tab, first), index: place }));
    return shown.filter((tab) => ids.has(tab.id) && (active ?? tab.active) === tab.active && (index ?? tab.index) === tab.index);
  }
  tabs.query = (filter, done) => answer(ask(filter ?? {}), done);
  // The engine gives no tab back: Brume opens it itself, a moment later.
  const create = tabs.create.bind(tabs);
  async function open(choice) {
    const former = new Set((await query({})).map(({ id }) => id));
    const given = await create(choice);
    if (given) return given;
    for (let tries = 0; tries < 40; tries += 1) {
      const fresh = (await query({})).find((tab) => !former.has(tab.id) && isTab(tab) && (tab.url || tab.pendingUrl));
      if (fresh) return seen(fresh, await front());
      await new Promise((then) => setTimeout(then, 50));
    }
    return undefined;
  }
  tabs.create = (choice, done) => answer(open(choice ?? {}), done);
  // Without the number of a window, the engine takes the picture of the small one.
  const capture = tabs.captureVisibleTab.bind(tabs);
  tabs.captureVisibleTab = (...parts) => {
    const done = parts.find((part) => typeof part === "function");
    const options = parts.find((part) => part && typeof part === "object");
    const shown = async () => (Number(parts[0] ?? -1) >= 0 ? parts[0] : (await ask({ active: true, currentWindow: true }))[0]?.windowId);
    const picture = shown().then((id) => capture(id, options ?? {}));
    return done ? void picture.then(done, () => done()) : picture;
  };
  const { getLastFocused, get: getWindow } = windows;
  async function whole({ populate } = {}) {
    const id = (await front())?.windowId;
    const window = await (id === undefined ? getLastFocused.call(windows) : getWindow.call(windows, id));
    return { ...window, type: "normal", focused: true, ...(populate && { tabs: await ask({}) }) };
  }
  for (const name of ["getCurrent", "getLastFocused"]) {
    windows[name] = (choice, done) => (typeof choice === "function" ? answer(whole(), choice) : answer(whole(choice), done));
  }
  windows.get = (_, choice, done) => windows.getCurrent(choice ?? {}, done);
  windows.getAll = (choice, done) => {
    const all = whole(typeof choice === "function" ? {} : choice).then((window) => [window]);
    return answer(all, typeof choice === "function" ? choice : done);
  };
  // For the engine, closing the window of a tab closes the one of Brume.
  windows.remove = (id, done) => answer(query({ windowId: id }).then((found) => tabs.remove(found.map((tab) => tab.id))), done);
  // The engine would open windows of its own, outside Brume.
  tabs.duplicate = (id, done) => answer(tabs.get(id).then(({ url }) => tabs.create({ url })), done);
  if (options) runtime.openOptionsPage = (done) => answer(tabs.create({ url: own(options).href }).then(() => {}), done);
  if (isPage || self.brumeIsNew === true) return;

  // Brume gives its extensions to the engine again at each start, as if they were new. They still need the event, to register
  // their alarms and their menus, but not to open their page of welcome.
  const { onInstalled } = runtime;
  const previousVersion = self.brumeFormer ?? manifest.version;
  const calls = new Map();
  const [add, remove, has] = ["addListener", "removeListener", "hasListener"].map((name) => onInstalled[name].bind(onInstalled));
  onInstalled.addListener = (listener) => {
    const call = (details) => listener(details.reason === "install" ? { ...details, reason: "update", previousVersion } : details);
    if (!calls.has(listener)) calls.set(listener, call);
    add(calls.get(listener));
  };
  onInstalled.removeListener = (listener) => remove(calls.get(listener) ?? listener);
  onInstalled.hasListener = (listener) => has(calls.get(listener) ?? listener);
})();
