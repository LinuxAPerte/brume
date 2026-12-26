// The tabs, on the side or at the top.

import { send, setting, state } from "./bridge.js";
import { companion } from "./companion.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { isSimple } from "./look.js";
import { host, icon, iconButton, shortAddress, tabIcon } from "./parts.js";
import { openPanel } from "./panels.js";
import { lookAway, lookSoon } from "./simple/column.js";

/** Distance in pixels before a press becomes a move. */
const DRAG_DISTANCE = 5;

/** Milliseconds that the mouse stays on a tab before a press is likely. */
const APPROACH = 80;

let drag = null;
let approach = null;

export function tabTitle(tab) {
  if (tab.veiled) return t("tab.veiled");
  if (tab.kind === "new-tab") return t("tab.new");
  if (tab.kind === "settings") return t("settings.title");
  // The tabs opened from one site would all have the same name.
  return tab.title || (!tab.waiting && host(tab.url)) || shortAddress(tab.url);
}

/** Its view is closed, or its scripts are stopped. */
export const isAsleep = (tab) => tab.kind === "page" && ["suspended", "closed"].includes(tab.sleep);

const isVertical = () => state.settings.tabLayout === "vertical";

/** The rows among which a tab moves. The simple style gives their own place to the pinned tabs and the folded groups. */
function movable(row) {
  const { list, groups } = state.tabs;
  const hasFixedPlace = ({ dataset }) => {
    const { pin, group } = list.find((tab) => tab.id === Number(dataset.tab)) ?? {};
    return pin != null || groups.some((one) => one.id === group && one.isFolded);
  };
  const rows = [...row.closest(".tabs").querySelectorAll("[data-tab]")];
  return isSimple() ? rows.filter((one) => !hasFixedPlace(one)) : rows;
}

/** Moves the tab as soon as the pointer passes the middle of another one. */
function onpointermove(event) {
  if (!drag) return;
  const position = isVertical() ? event.clientY : event.clientX;
  if (!drag.isMoving && Math.abs(position - drag.start) < DRAG_DISTANCE) return;
  if (!drag.isMoving) {
    drag.isMoving = true;
    event.currentTarget.setPointerCapture(event.pointerId);
  }
  const index = movable(event.currentTarget).filter((row) => {
    const box = row.getBoundingClientRect();
    const middle = isVertical() ? box.top + box.height / 2 : box.left + box.width / 2;
    return Number(row.dataset.tab) !== drag.id && middle < position;
  }).length;
  if (index !== drag.index) {
    drag.index = index;
    send("move-tab", { id: drag.id, index });
  }
}

function onkeydown(event) {
  const rows = [...event.currentTarget.closest(".tabs").querySelectorAll("[data-tab]")];
  const current = rows.indexOf(event.currentTarget);
  const moves = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };
  const id = Number(event.currentTarget.dataset.tab);
  if (event.target !== event.currentTarget) return;
  if (event.key in moves) rows[(current + moves[event.key] + rows.length) % rows.length].focus();
  else if (event.key === "Enter" || event.key === " ") send("select-tab", { id });
  else if (event.key === "Delete") send("close-tab", { id });
  else return;
  event.preventDefault();
}

export function tabRow(tab) {
  const isActive = tab.id === state.tabs.active;
  const title = tabTitle(tab);
  return h(
    "div",
    {
      class: `tab ${isActive ? "is-active" : ""} ${isAsleep(tab) ? "is-asleep" : ""}`,
      role: "tab",
      tabindex: isActive ? "0" : "-1",
      title: [title, tab.kind === "page" && !tab.veiled && tab.url, tab.gaveMemory && t("tab.gave-memory")]
        .filter(Boolean)
        .join("\n"),
      "aria-selected": isActive,
      "data-tab": tab.id,
      key: tab.id,
      onpointerdown: (event) => {
        if (event.button !== 0 || event.target.closest("button")) return;
        const start = isVertical() ? event.clientY : event.clientX;
        drag = { id: tab.id, index: movable(event.currentTarget).indexOf(event.currentTarget), start, isMoving: false };
        lookAway();
        send("select-tab", { id: tab.id });
      },
      onpointerenter: (event) => {
        lookSoon(event, tab);
        clearTimeout(approach);
        if (tab.sleep === "closed") approach = setTimeout(() => send("approach-tab", { id: tab.id }), APPROACH);
      },
      onpointerleave: () => {
        lookAway();
        clearTimeout(approach);
      },
      onpointermove,
      onpointerup: () => (drag = null),
      onpointercancel: () => (drag = null),
      onauxclick: (event) => event.button === 1 && send("close-tab", { id: tab.id }),
      oncontextmenu: (event) => {
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        // Opened with the keyboard, the event has no position.
        const [x, y] = event.clientX ? [event.clientX, event.clientY] : [box.left, box.bottom];
        openPanel("tab-menu", { tab: tab.id, x, y });
      },
      onkeydown,
    },
    tab.waiting && !tab.veiled
      ? h("span", { class: "tab-waiting", role: "img", "aria-label": t("tab.waiting"), key: "waiting" }, tabIcon(tab))
      : tabIcon(tab),
    h("span", { class: "tab-title" }, title),
    tab.asking && !isActive && h("span", { class: "tab-asking", role: "img", "aria-label": t("tab.asking"), key: "asking" }),
    (tab.playing || tab.muted) &&
      iconButton(
        tab.muted ? "speaker-slash" : "speaker-high",
        t(tab.muted ? "tab.unmute" : "tab.mute"),
        () => send("mute-tab", { id: tab.id, muted: !tab.muted }),
        { class: "tab-sound", isSmall: true, tabindex: "-1", key: "sound" },
      ),
    iconButton("x", t("tab.close"), () => send("close-tab", { id: tab.id }), {
      class: "tab-close",
      isSmall: true,
      tabindex: "-1",
      key: "close",
    }),
  );
}

export function tabList() {
  return h(
    "div",
    {
      class: "tabs",
      role: "tablist",
      "aria-label": t("tab.list"),
      "aria-orientation": isVertical() ? "vertical" : "horizontal",
      key: "tabs",
      onwheel: (event) => {
        if (!isVertical()) event.currentTarget.scrollLeft += event.deltaY;
      },
    },
    state.tabs.list.map(tabRow),
  );
}

export function newTabButton() {
  const label = t("tab.new");
  return h(
    "button",
    {
      type: "button",
      class: "new-tab",
      title: `${label} (Ctrl T)`,
      "aria-label": label,
      key: "new-tab",
      onclick: () => send("run", { action: "new-tab" }),
    },
    icon("plus"),
    h("span", {}, label),
  );
}

export function sidebar() {
  const isCollapsed = state.settings.sidebarCollapsed;
  return h(
    "aside",
    { class: `sidebar ${isCollapsed ? "is-collapsed" : ""}`, key: "sidebar" },
    h(
      "div",
      { class: "sidebar-top", "data-drag": "" },
      iconButton(
        "sidebar-simple",
        t(isCollapsed ? "sidebar.expand" : "sidebar.collapse"),
        () => setting("sidebarCollapsed", !isCollapsed),
        { "aria-pressed": !isCollapsed },
      ),
    ),
    tabList(),
    newTabButton(),
    h("div", { class: "sidebar-rest", "data-drag": "" }),
    !isCollapsed && companion(),
  );
}

let shown = null;

/** Keeps the active tab in sight when it changes. */
export function followActiveTab() {
  if (shown === state.tabs.active) return;
  shown = state.tabs.active;
  document.querySelector(".tab.is-active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
}
