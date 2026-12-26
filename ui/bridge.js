// Link with the browser. It owns the state; the interface shows it and sends commands.

const host = window.chrome.webview;

/** Sent by the browser, part by part. */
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
    // At the start, the parts of the state arrive one after the other.
    if (state.settings && state.blocker) draw();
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

/** `handlers` receives the messages that are not a part of the state. */
export function start(drawing, handlers) {
  draw = drawing;
  host.addEventListener("message", ({ data }) => {
    if (data.type === "state") {
      state[data.part] = data.value;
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
  return page?.kind === "page" && page.painted && !page.problem;
}
