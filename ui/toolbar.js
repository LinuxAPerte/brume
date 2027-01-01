// Buttons around the address bar, and those of the window.

import { addressBar } from "./address.js";
import { send, setting, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { hasNewFailure, overallProgress } from "./downloads.js";
import { extensionButtons } from "./extensions.js";
import { t } from "./i18n.js";
import { hasButton, isSimple } from "./look.js";
import { mullvadButton } from "./mullvad.js";
import { icon, iconButton, progress } from "./parts.js";
import { togglePanel } from "./panels.js";
import { overviewButton } from "./column.js";
import { newTabButton, tabList } from "./tabs.js";

const run = (action) => () => send("run", { action });

/** Asks for the menu of `visits.js`. */
const listVisits = (isBack) => (event) => {
  event.preventDefault();
  send("list-visits", { isBack });
};

function navigation() {
  const { page } = state;
  const isPage = page?.kind === "page";
  const canStop = isPage && page.loading;
  return h(
    "div",
    { class: "toolbar-group", key: "navigation" },
    iconButton("arrow-left", t("nav.back"), run("back"), {
      disabled: !page?.canGoBack,
      id: "back-button",
      oncontextmenu: listVisits(true),
    }),
    iconButton("arrow-right", t("nav.forward"), run("forward"), {
      disabled: !page?.canGoForward,
      class: "forward-button",
      id: "forward-button",
      oncontextmenu: listVisits(false),
    }),
    iconButton(
      canStop ? "x" : "arrow-clockwise",
      t(canStop ? "nav.stop" : "nav.reload"),
      run(canStop ? "stop" : "reload"),
      { disabled: !isPage, id: "reload-button" },
    ),
  );
}

function downloadsButton() {
  const has = (wanted) => state.downloads.some((item) => item.state === wanted);
  const isRunning = has("running");
  const isAsking = has("dangerous");
  const isBroken = hasNewFailure();
  if (!hasButton("downloads") && !isRunning && !isAsking && !isBroken) return null;
  const label = t(`download.title${isAsking ? "-asking" : isBroken ? "-broken" : ""}`);
  return h(
    "button",
    {
      type: "button",
      id: "downloads-button",
      class: `icon-button downloads-button ${isRunning ? "is-running" : ""} ${isAsking || isBroken ? "is-asking" : ""}`,
      title: `${label} (Ctrl J)`,
      "aria-label": label,
      "aria-expanded": view.panel?.name === "downloads",
      onclick: () => togglePanel("downloads"),
      key: "downloads",
    },
    icon("download-simple"),
    isRunning && progress(label, overallProgress()),
  );
}

/** Buttons that are only there when the user wants them. */
function wantedButtons() {
  return [
    hasButton("reopen") &&
      iconButton("reopen", t("action.reopen-tab"), run("reopen-tab"), {
        class: "wanted-button",
        disabled: !state.tabs.canReopen,
        key: "reopen",
      }),
    hasButton("bookmarks") &&
      iconButton("bookmarks", t("newtab.bookmarks"), () => togglePanel("bookmarks"), {
        id: "bookmarks-button",
        class: "wanted-button",
        "aria-expanded": view.panel?.name === "bookmarks",
        key: "bookmarks",
      }),
  ];
}

/** Only there when the window is missing from the shared screens. */
function veilButton() {
  const { veil } = state.window;
  const isForSite = veil === "site";
  return (
    veil &&
    iconButton(
      "eye-slash",
      t(isForSite ? "veil.site" : "veil.window"),
      isForSite ? () => togglePanel("site") : run("veil"),
      { id: "veil-button", key: "veil", class: "veil-button" },
    )
  );
}

function windowControls() {
  const { maximized } = state.window;
  const control = (action, symbol, label, extra = "") =>
    h(
      "button",
      {
        type: "button",
        class: `window-control ${extra}`,
        title: t(label),
        "aria-label": t(label),
        tabindex: "-1",
        onclick: () => send("window", { action }),
      },
      icon(symbol, "is-small"),
    );
  return h(
    "div",
    { class: "window-controls", key: "window" },
    control("minimize", "minus", "window.minimize"),
    maximized
      ? control("maximize", "copy", "window.restore")
      : control("maximize", "square", "window.maximize"),
    control("close", "x", "window.close", "is-close"),
  );
}

function columnButton() {
  const isCollapsed = state.settings.sidebarCollapsed;
  return iconButton(
    "sidebar-simple",
    t(isCollapsed ? "sidebar.expand" : "sidebar.collapse"),
    () => setting("sidebarCollapsed", !isCollapsed),
    { class: "column-button", "aria-pressed": !isCollapsed, key: "column" },
  );
}

export function toolbar(hasWindowControls) {
  return h(
    "header",
    { class: "toolbar", "data-drag": "", key: "toolbar", "aria-label": t("nav.toolbar") },
    hasWindowControls && columnButton(),
    navigation(),
    // The new tab page has its own field, larger.
    state.page?.kind === "new-tab" ? h("span", { class: "address-rest", key: "address" }) : addressBar(),
    h(
      "div",
      { class: "toolbar-group", key: "tools" },
      veilButton(),
      !hasWindowControls && isSimple() && hasButton("overview") && overviewButton(),
      (hasButton("mullvad") || state.settings.mullvad) && mullvadButton(),
      wantedButtons(),
      extensionButtons(),
      downloadsButton(),
      iconButton("dots-three", t("menu.title"), () => togglePanel("menu"), {
        id: "menu-button",
        "aria-haspopup": "menu",
        "aria-expanded": view.panel?.name === "menu",
        "data-news": Boolean(state.update?.version),
      }),
    ),
    hasWindowControls && windowControls(),
  );
}

/** Tabs and window buttons, when the tabs are at the top. */
export function tabStrip() {
  return h(
    "div",
    { class: "tab-strip", "data-drag": "", key: "strip" },
    isSimple() && h("img", { class: "strip-logo", src: "art/logo.png", alt: "", key: "logo" }),
    tabList(),
    newTabButton(),
    h("span", { class: "spacer" }),
    windowControls(),
  );
}
