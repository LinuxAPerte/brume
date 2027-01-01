// The tabs, on the side or at the top.

import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { holdTab } from "./drag.js";
import { t } from "./i18n.js";
import { host, icon, iconButton, shortAddress, tabIcon } from "./parts.js";
import { openPanel } from "./panels.js";
import { groupsAndTabs, lookAway, lookSoon } from "./column.js";

/** Milliseconds that the mouse stays on a tab before a press is likely. */
const APPROACH = 80;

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
      class: `tab ${isActive ? "is-active" : ""} ${isAsleep(tab) ? "is-asleep" : ""} ${tab.pin === null ? "" : "is-pinned"}`,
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
        holdTab(event, tab.id);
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

/** The tabs at the top. */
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
    state.tabs.list.filter((tab) => tab.pin !== null).map(tabRow),
    groupsAndTabs(false),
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

let shown = null;

/** Keeps the active tab in sight when it changes, or when the tabs go to another side. */
export function followActiveTab() {
  const place = `${state.settings.tabLayout} ${state.tabs.active}`;
  if (shown === place) return;
  shown = place;
  document.querySelector(".tab.is-active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
}
