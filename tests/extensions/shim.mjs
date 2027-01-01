// The first script of the extensions, without a browser: a false engine answers like the real one did in the trial of
// `docs/extensions.md`. Each view is a window of the kind "popup" with one tab, and the small window is one of them.

import { deepEqual, equal } from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const shim = readFileSync(process.argv[2], "utf8");
const HOME = "chrome-extension://aaaa/";
const POPUP = `${HOME}ui/popup.html`;

/** One extension in one engine. */
function start({ version = "1.0", options = "options.html" } = {}) {
  const views = new Map([[1, "https://a.example/"], [2, "https://a.example/"], [3, "https://b.example/"]]);
  const channels = new Set();
  const nested = new Set();
  const calls = [];
  let focused = 2;

  const tab = (id) => ({ id, windowId: id * 10, active: true, url: views.get(id) });
  const query = async ({ windowId, windowType, currentWindow, lastFocusedWindow, active, url }, own) => [...views.keys()].map(tab)
    .filter((it) => (windowId ?? it.windowId) === it.windowId && (windowType ?? "popup") === "popup")
    .filter((it) => !currentWindow || it.id === own)
    .filter((it) => lastFocusedWindow === undefined || lastFocusedWindow === (it.id === focused))
    .filter((it) => (active ?? true) && (url ?? it.url) === it.url);

  class Channel {
    constructor() { channels.add(this); }
    postMessage(data) {
      const others = [...channels].filter((it) => it !== this);
      setTimeout(() => others.forEach((it) => it.onmessage?.({ data })), 1);
    }
  }

  /** A page of the extension, or its background code when there is no address. */
  function open(address, id, { isNested = false, globals } = {}) {
    const installed = new Set();
    const own = id ?? 0;
    const chrome = {
      tabs: {
        query: (filter) => query(filter, own || focused),
        get: async (wanted) => { if (!views.has(wanted)) throw new Error("no such tab"); return tab(wanted); },
        remove: async (ids) => calls.push(["remove tabs", ...ids]),
        create: async ({ url }) => { calls.push(["create", url]); return tab(1); },
        duplicate: () => calls.push("a window outside Brume"),
        captureVisibleTab: async (windowId) => windowId,
      },
      windows: {
        get: async (wanted, choice) => ({ id: wanted, type: "popup", choice }),
        getCurrent: async () => ({ id: (own || focused) * 10, type: "popup" }),
        getLastFocused: async () => ({ id: focused * 10, type: "popup" }),
        remove: () => calls.push("Brume is closed"),
      },
      runtime: {
        id: "aaaa",
        getManifest: () => ({ version, action: { default_popup: "/ui/popup.html" }, options_ui: { page: options } }),
        openOptionsPage: () => calls.push("a window outside Brume"),
        onInstalled: {
          addListener: (listener) => installed.add(listener),
          removeListener: (listener) => installed.delete(listener),
          hasListener: (listener) => installed.has(listener),
        },
      },
    };
    const leaving = [];
    class Own extends Channel { constructor() { super(); leaving.push(() => setTimeout(() => channels.delete(this))); } }
    const page = address && { document: {}, location: { href: address }, addEventListener: (kind, then) => kind === "pagehide" && leaving.push(then) };
    const list = () => [...views].filter(([, url]) => url.startsWith(HOME));
    const client = ([number, url]) => ({ id: `client ${number}`, url, frameType: nested.has(number) ? "nested" : "top-level" });
    const clients = { matchAll: async () => list().map(client) };
    const world = createContext({ chrome, BroadcastChannel: Own, URL, setTimeout, queueMicrotask, ...(page ?? { clients }), ...globals });
    world.self = world;
    world.top = isNested ? {} : world;
    runInContext(shim, world);
    if (isNested) nested.add(id);
    if (id) { views.set(id, address); focused = id; }
    const close = () => { leaving.forEach((then) => then()); views.delete(id); focused = 2; };
    return { chrome, world, close, install: (details) => installed.forEach((listener) => listener(details)) };
  }
  return { open, calls, focus: (id) => (focused = id) };
}

const FILTERS = [{ active: true, currentWindow: true }, { active: true, lastFocusedWindow: true }, { active: true, lastFocusedWindow: true, windowType: "normal" }];
const ids = async (chrome, filter) => (await chrome.tabs.query(filter)).map(({ id }) => id);
/** The shim waits for Brume during one second at most: this answer came without waiting. */
const quick = async (promise) => {
  const before = performance.now();
  const answer = await promise;
  equal(performance.now() - before < 500, true, "it waited");
  return answer;
};
const wait = (time) => new Promise((done) => setTimeout(done, time));

// Without a small window, the engine is right, and only the kind of the windows changes.
{
  const { open, focus } = start();
  const background = open();
  for (const filter of FILTERS) deepEqual(await ids(background.chrome, filter), [2]);
  focus(3);
  for (const filter of FILTERS) deepEqual(await ids(background.chrome, filter), [3]);
  deepEqual(await ids(background.chrome, {}), [1, 2, 3]);
  deepEqual(await ids(background.chrome, { windowType: "normal", url: "https://b.example/" }), [3]);
  // They are the tabs of one window, and only one is in front.
  deepEqual(await ids(background.chrome, { currentWindow: true }), [1, 2, 3]);
  deepEqual(await ids(background.chrome, { active: false }), [1, 2]);
  deepEqual(await ids(background.chrome, { index: 1 }), [2]);
  for (const other of [{ lastFocusedWindow: false }, { currentWindow: false }, { windowType: "popup" }]) equal((await ids(background.chrome, other)).length, 0);
  const seen = await background.chrome.tabs.query({});
  deepEqual(seen.map((it) => [it.index, it.active, it.windowId]), [[0, false, 30], [1, false, 30], [2, true, 30]]);
  const { type, id } = await background.chrome.windows.getLastFocused();
  deepEqual([type, id], ["normal", 30]);
}

// With one, both see the tab behind it, even when another tab has the same address, and whenever Brume says it.
for (const isEarly of [true, false]) {
  const { open } = start();
  const background = open();
  const popup = open(POPUP, 9);
  const say = () => runInContext("self.brumeTab = 2", popup.world);
  if (isEarly) say(); else setTimeout(say, 60);
  for (const { chrome } of [popup, background]) {
    for (const filter of FILTERS) deepEqual(await ids(chrome, filter), [2]);
    for (const name of ["getCurrent", "getLastFocused"]) {
      const window = await chrome.windows[name]({ populate: true, windowTypes: ["normal"] });
      // A copy: the objects of another world have another prototype.
      const { tabs, ...others } = structuredClone(window);
      deepEqual(others, { id: 20, type: "normal", focused: true, choice: undefined });
      deepEqual(tabs.map((it) => [it.id, it.active]), [[1, false], [2, true], [3, false]]);
    }
    equal((await chrome.windows.getAll()).length, 1);
    deepEqual(await new Promise((done) => chrome.tabs.query(FILTERS[0], done)).then((tabs) => tabs.map((it) => it.id)), [2]);
    equal((await new Promise((done) => chrome.windows.getCurrent(done))).id, 20);
  }
  popup.close();
  await wait(5);
  deepEqual(await ids(background.chrome, FILTERS[1]), [2]);

  // The next one is over another tab.
  const next = open(POPUP, 10);
  runInContext("self.brumeTab = 3", next.world);
  deepEqual(await ids(background.chrome, FILTERS[0]), [3]);
}

// The engine stops the background code when it does nothing: it asks again when it wakes up.
{
  const { open } = start();
  const popup = open(POPUP, 9);
  runInContext("self.brumeTab = 3", popup.world);
  await wait(5);
  deepEqual(await ids(open().chrome, FILTERS[1]), [3]);
}

// A page of options in a tab is a page like the others. Nobody waits when Brume says nothing.
{
  const { open } = start();
  const options = open(`${HOME}options.html`, 8);
  deepEqual(await quick(ids(options.chrome, FILTERS[0])), [8]);
  const popup = open(POPUP, 9);
  deepEqual(await ids(popup.chrome, FILTERS[0]), [9]);
}

// Dark Reader has the same page for its options and for its small window. Open in a tab, it is waited for once.
{
  const { open } = start({ options: "ui/popup.html" });
  const background = open();
  const options = open(POPUP, 8);
  for (const { chrome } of [options, background]) {
    deepEqual(await ids(chrome, FILTERS[0]), [8]);
    deepEqual(await quick(ids(chrome, FILTERS[0])), [8]);
  }
  for (const isLate of [false, true]) {
    const popup = open(POPUP, 9);
    const say = () => runInContext("self.brumeTab = 3", popup.world);
    if (!isLate) setTimeout(say, 60);
    deepEqual(await ids(background.chrome, FILTERS[0]), isLate ? [9] : [3]);
    if (isLate) say();
    await wait(5);
    deepEqual(await quick(ids(background.chrome, FILTERS[0])), [3]);
    popup.close();
    await wait(5);
    await ids(background.chrome, FILTERS[0]);
    deepEqual(await quick(ids(background.chrome, FILTERS[0])), [2]);
  }
}

// This page can also be in a frame of a site: there, the tab is the one of the site.
{
  const { open } = start();
  const background = open();
  const frame = open(POPUP, 9, { isNested: true });
  for (const { chrome } of [frame, background]) deepEqual(await quick(ids(chrome, FILTERS[0])), [9]);
}

// The picture is the one of the tab, even when the small window asks for it.
{
  const { open } = start();
  const background = open();
  equal(await background.chrome.tabs.captureVisibleTab(), 20);
  const popup = open(POPUP, 9, { globals: { brumeTab: 3 } });
  await wait(5);
  for (const { chrome } of [popup, background]) {
    equal(await chrome.tabs.captureVisibleTab(null, { format: "png" }), 30);
    equal(await new Promise((done) => chrome.tabs.captureVisibleTab({ format: "png" }, done)), 30);
    equal(await chrome.tabs.captureVisibleTab(10, {}), 10);
  }
}

// Nothing opens outside Brume, and nothing closes it.
{
  const { open, calls } = start();
  const { chrome } = open();
  await chrome.windows.remove(20);
  await chrome.tabs.duplicate(3);
  equal(await chrome.runtime.openOptionsPage(), undefined);
  await new Promise((done) => chrome.runtime.openOptionsPage(done));
  const options = ["create", `${HOME}options.html`];
  deepEqual(calls, [["remove tabs", 2], ["create", "https://b.example/"], options, options]);
}

// An extension is only new once, but it always gets the event.
{
  const begin = async (globals, reason = "install") => {
    const { install, chrome } = start({ version: "1.1" }).open(undefined, undefined, { globals });
    const { onInstalled } = chrome.runtime;
    const seen = [];
    const [one, other, gone] = ["one", "other", "gone"].map((name) => (details) => seen.push([name, details.reason, details.previousVersion]));
    for (const listener of [one, other, gone, one]) onInstalled.addListener(listener);
    onInstalled.removeListener(gone);
    deepEqual([one, other, gone].map((listener) => onInstalled.hasListener(listener)), [true, true, false]);
    install({ reason });
    return seen;
  };
  const both = (...end) => [["one", ...end], ["other", ...end]];
  deepEqual(await begin({ brumeIsNew: true }), both("install", undefined));
  deepEqual(await begin({}), both("update", "1.1"));
  deepEqual(await begin({ brumeFormer: "1.0" }), both("update", "1.0"));
  deepEqual(await begin({}, "chrome_update"), both("chrome_update", undefined));
}

// A page without these functions, such as one in a closed box, is left alone.
runInContext(shim, createContext({ chrome: {} }));
runInContext(shim, createContext({}));
