// Actions offered by the palette and the main menu. The names are those of the browser, which
// also owns the keyboard shortcuts.

import { change, send, setting, showsPage, state } from "./bridge.js";
import { isLinux, t } from "./i18n.js";
import { openPanel } from "./panels.js";
import { openSection } from "./settings.js";

const run = (action) => () => send("run", { action });
const always = () => true;
const activeTab = () => state.tabs.list.find((tab) => tab.id === state.tabs.active);
const hasPage = () => state.page?.kind === "page";

/** `keys` is only shown. */
export const ACTIONS = [
  { name: "new-tab", icon: "plus", keys: "Ctrl T" },
  { name: "close-tab", icon: "x", keys: "Ctrl W" },
  { name: "reopen-tab", icon: "reopen", keys: "Ctrl Maj T", when: () => state.tabs.canReopen },
  { name: "reload", icon: "arrow-clockwise", keys: "Ctrl R", when: hasPage },
  { name: "bookmark", icon: "star", keys: "Ctrl D", when: hasPage },
  { name: "bubble", icon: "bubble", keys: "Ctrl Maj B", when: () => isLinux() && hasPage() },
  { name: "group", icon: "group", keys: "Alt Maj G", when: () => activeTab()?.pin === null },
  { name: "find", icon: "file-magnifying-glass", keys: "Ctrl F", when: showsPage },
  { name: "capture", icon: "screenshot", keys: "Ctrl Maj S", when: showsPage },
  { name: "print", icon: "printer", keys: "Ctrl P", when: showsPage },
  { name: "fullscreen", icon: "corners-out", keys: "F11" },
  { name: "read", icon: "book-open", keys: "F8", when: () => state.page?.readable },
  { name: "veil", icon: "eye-slash", keys: "F9", when: () => !isLinux() },
  { name: "downloads", icon: "download-simple", keys: "Ctrl J" },
  { name: "settings", icon: "gear", keys: "Ctrl ," },
].map(({ when = always, ...action }) => ({ ...action, when, run: run(action.name) }));

/** What only the palette offers. */
const SWITCHES = [
  {
    name: "overview",
    icon: "grid",
    run: () => openPanel("overview"),
  },
  {
    name: "layout",
    get icon() {
      return state.settings.tabLayout === "vertical" ? "browser" : "sidebar-simple";
    },
    run: () =>
      setting("tabLayout", state.settings.tabLayout === "vertical" ? "horizontal" : "vertical"),
  },
  {
    name: "blocker",
    icon: "shield-check",
    run: () => setting("blocker", !state.settings.blocker),
  },
  {
    name: "moving",
    icon: "suitcase",
    run: () => openSection("moving"),
  },
  {
    name: "passwords",
    icon: "key",
    run: () => openSection("passwords"),
  },
  {
    name: "mullvad",
    icon: "tunnel",
    run: () => change({ panel: { name: "mullvad" } }),
  },
];

export function availableActions() {
  return [...ACTIONS, ...SWITCHES.map((item) => ({ when: always, ...item }))]
    .filter((action) => action.when())
    .map((action) => ({ ...action, label: label(action.name), keys: keys(action.keys) }));
}

export function label(name) {
  const { settings } = state;
  if (name === "layout") {
    return t(settings.tabLayout === "vertical" ? "action.layout-top" : "action.layout-side");
  }
  if (name === "blocker") return t(settings.blocker ? "action.blocker-off" : "action.blocker-on");
  if (name === "group") {
    const group = state.tabs.groups.find((known) => known.id === activeTab()?.group);
    return t(group ? (group.isFolded ? "group.unfold" : "group.fold") : "group.new");
  }
  if (name === "veil" && state.window.veil === "window") return t("action.veil-off");
  if (name === "bookmark" && state.page?.bookmark) return t("action.bookmark-edit");
  return t(`action.${name}`);
}

/** The shift key is not called the same in both languages. */
export function keys(text) {
  return text?.replace("Maj", t("key.shift"));
}
