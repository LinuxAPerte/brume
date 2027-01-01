// Link with the browser. It owns the state; the interface shows it and sends commands.

const host = window.chrome.webview;

/** Sent by the browser: the parts that changed, together. */
export const state = {
  window: { maximized: false, fullscreen: false, focused: true },
  tabs: { list: [], active: null, canReopen: false },
  page: null,
  settings: null,
  bookmarks: [],
  vault: { logins: [] },
  import: { step: { name: "closed" }, records: [], pages: 0 },
  downloads: [],
  sandbox: "missing",
  analysis: { hasKey: false, isOn: false },
  question: null,
  menu: null,
  blocker: null,
  proxy: "off",
  offer: null,
  extension: {},
  extensions: [],
};

/** What only the interface knows: the open panel and what is being typed. */
export const view = { panel: null };

let draw = () => {};
let isScheduled = false;

/** Draws again once the current event is handled. */
export function refresh() {
  if (isScheduled) return;
  isScheduled = true;
  queueMicrotask(() => {
    isScheduled = false;
    if (state.settings) draw();
  });
}

export function change(changes) {
  Object.assign(view, changes);
  refresh();
}

export function send(cmd, data) {
  host.postMessage({ cmd, ...data });
}

/** Changes one setting. */
export function setting(name, value) {
  send("set", { change: { [name]: value } });
}

/** What did not change in the tabs is left out, and a tab that did not change is only named: see `state/tabs.rs`. */
function completeTabs(news) {
  const known = new Map(state.tabs.list.map((tab) => [tab.id, tab]));
  const list = news.list?.map((tab) => known.get(tab) ?? tab) ?? state.tabs.list;
  return { ...state.tabs, ...news, list };
}

/** `handlers` receives the messages that are not a part of the state. */
export function start(drawing, handlers) {
  draw = drawing;
  host.addEventListener("message", ({ data }) => {
    if (data.type === "state") {
      const { tabs, ...parts } = data.parts;
      if (tabs) parts.tabs = completeTabs(tabs);
      Object.assign(state, parts);
      refresh();
    } else handlers[data.type](data);
  });
}

export function activeTab() {
  return state.tabs.list.find((tab) => tab.id === state.tabs.active);
}

/** The page itself is visible, under the interface. */
export function showsPage() {
  const { page } = state;
  return page?.kind === "page" && page.painted && !page.problem && !page.reading;
}
