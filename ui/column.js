// The tabs with their groups, in the column or at the top, and what is around them in the column.

import { send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { hasButton, isColumnNarrow, isSimple } from "./look.js";
import { bookmarkIcon, button, icon, iconButton, tabIcon } from "./parts.js";
import { closePanel, openPanel, togglePanel } from "./panels.js";
import { isAsleep, tabRow } from "./tabs.js";

/** Milliseconds that the mouse stays on a folded group before its list opens, or out of it before it closes. */
const LINGER = 160;
/** Time on a tab before its page is shown. */
const REST = 600;

const isAtTop = () => state.settings.tabLayout === "horizontal";
const run = (action) => () => send("run", { action });
export const inGroup = (id) => state.tabs.list.filter((tab) => tab.group === id);
export const groupName = (group) => group.name || t("group.unnamed");

export function groupLabel(group) {
  return h("span", { class: "group-label", "data-colour": group.colour }, groupName(group));
}

function finder(isCollapsed) {
  const search = t("overview.find");
  return h(
    "div",
    { class: "finder", key: "finder" },
    h(
      "button",
      { type: "button", class: "find-tab", title: `${search} (Ctrl K)`, "aria-label": search, onclick: () => openPanel("palette") },
      icon("magnifying-glass"),
      !isCollapsed && [h("span", {}, search), h("kbd", {}, "Ctrl K")],
    ),
    !isCollapsed && !isSimple() && hasButton("overview") && overviewButton(),
  );
}

export const overviewButton = () =>
  iconButton("grid", t("overview.title"), () => togglePanel("overview"), {
    id: "overview-button",
    class: "find-all",
    "aria-expanded": view.panel?.name === "overview",
    key: "overview",
  });

function pinTile(pin) {
  const tab = state.tabs.list.find((known) => known.pin === pin.id);
  const isActive = Boolean(tab) && tab.id === state.tabs.active;
  const title = pin.veiled ? t("tab.veiled") : pin.title;
  return h(
    "button",
    {
      type: "button",
      class: `pin ${isActive ? "is-active" : ""}`,
      title: tab?.news ? `${title}\n${t("pin.news")}` : title,
      "aria-label": tab?.news ? `${title}, ${t("pin.news")}` : title,
      "aria-current": isActive ? "page" : null,
      key: pin.id,
      onclick: () => send("group", { action: "open-pin", id: pin.id }),
      onauxclick: (event) => event.button === 1 && tab && send("close-tab", { id: tab.id }),
      oncontextmenu: (event) => {
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        openPanel("tab-menu", { pin: pin.id, tab: tab?.id, x: event.clientX || box.left, y: event.clientY || box.bottom });
      },
    },
    pin.veiled ? icon("eye-slash") : tab?.icon ? tabIcon(tab, 16) : bookmarkIcon(pin, 16),
    tab?.news && !isActive && h("span", { class: "pin-news", key: "news" }),
  );
}

let linger = null;

/** Under a tag at the top, or next to the column: the tabs stay in sight. */
export function besideOf(dom) {
  const { top, right, bottom, left } = dom.getBoundingClientRect();
  return isAtTop() ? { x: left, y: bottom + 6 } : { x: right + 8, y: top };
}

/** The list of a folded group, next to the narrow column or under its tag. */
export function openSoon(event, group) {
  clearTimeout(linger);
  const { top, right, bottom, left } = event.currentTarget.getBoundingClientRect();
  const [x, y] = isAtTop() ? [left, bottom] : [right, top];
  linger = setTimeout(() => look("group-list", { group: group.id, x, y }), LINGER);
}

/** The mouse is there while the user may be typing in the page, which keeps the keyboard. */
const look = (name, data) => (!view.panel || view.panel.isLookedAt) && openPanel(name, { ...data, isLookedAt: true });

/** The page of the tab under the mouse, next to the column. */
export function lookSoon(event, tab) {
  if (!state.settings.hoverPreview || event.pointerType === "touch") return;
  if (view.panel || tab.id === state.tabs.active || state.settings.tabLayout !== "vertical") return;
  clearTimeout(linger);
  const { top } = event.currentTarget.getBoundingClientRect();
  const { right } = event.currentTarget.closest(".sidebar").getBoundingClientRect();
  linger = setTimeout(() => look("tab-look", { tab: tab.id, x: right, y: top }), REST);
}

export function lookAway() {
  if (view.panel?.name === "group-list") return;
  clearTimeout(linger);
  if (view.panel?.name === "tab-look") closePanel();
}

export function closeSoon() {
  clearTimeout(linger);
  linger = setTimeout(closeCard, LINGER);
}

function closeCard() {
  clearTimeout(linger);
  if (view.panel?.name === "group-list") closePanel();
}

export const stayOpen = () => clearTimeout(linger);

function groupHead(group, tabs, isCollapsed) {
  const { id, isFolded } = group;
  const hasCard = isCollapsed || isAtTop();
  const fold = () => {
    // The card of a folded label has nothing to say of an open one.
    if (isAtTop()) closeCard();
    send("group", { action: "fold", id, folded: !isFolded });
  };
  const count = h("span", { class: "group-count" }, String(tabs.length));
  return h(
    "button",
    {
      type: "button",
      class: "group-head",
      title: `${groupName(group)}\n${t(isFolded ? "group.unfold" : "group.fold")}\n${t("group.right-click")}`,
      "aria-label": `${groupName(group)}, ${t("group.count", { count: tabs.length })}`,
      "aria-expanded": !isFolded,
      key: "head",
      onclick: fold,
      onpointerenter: hasCard && (isCollapsed || isFolded) ? (event) => openSoon(event, group) : null,
      onpointerleave: hasCard ? closeSoon : null,
      oncontextmenu: (event) => {
        event.preventDefault();
        openPanel("group-edit", { group: id, ...besideOf(event.currentTarget) });
      },
    },
    isCollapsed
      ? h("span", { class: "group-tiles" }, firstIcons(tabs))
      : isAtTop()
        ? [groupLabel(group), isFolded && count]
        : [
            groupLabel(group),
            count,
            isFolded && h("span", { class: "group-icons" }, firstIcons(tabs)),
            icon(isFolded ? "caret-right" : "caret-down"),
          ],
  );
}

/** Each one has the key of its tab, as two of them can wait or be the same letter. */
const firstIcons = (tabs) => tabs.slice(0, 4).map((tab) => h("i", { key: tab.id }, tabIcon(tab)));

function groupSection(group, isCollapsed) {
  const tabs = inGroup(group.id);
  // At the top, the tab in use stays in sight next to a folded label.
  const shown = group.isFolded ? tabs.filter((tab) => isAtTop() && tab.id === state.tabs.active) : tabs;
  return h(
    "div",
    { class: "tab-group", role: "group", "aria-label": groupName(group), "data-colour": group.colour, "data-group": group.id, key: `group-${group.id}` },
    groupHead(group, tabs, isCollapsed),
    shown.length > 0 && h("div", { class: "group-tabs", key: "tabs" }, shown.map(tabRow)),
  );
}

/** Each group, then the tabs that are in none. */
export function groupsAndTabs(isCollapsed) {
  const others = state.tabs.list.filter((tab) => tab.pin === null && tab.group === null);
  return [state.tabs.groups.map((group) => groupSection(group, isCollapsed)), others.map(tabRow)];
}

/** The capsule at the bottom of the column, in the simple style. */
function dock(asleep) {
  const place = (name, symbol, label, onclick, props) =>
    h("button", { type: "button", title: label, onclick, key: name, ...props }, icon(symbol), h("span", {}, t(`dock.${name}`)));
  const opens = (panel, id) => ({ id, "aria-expanded": view.panel?.name === panel });
  const isHere = state.page?.kind === "settings";
  return h(
    "nav",
    { class: "dock", "aria-label": t("dock.title"), key: "dock" },
    hasButton("overview") &&
      place(
        "tabs",
        "grid",
        [t("overview.title"), asleep > 0 && t("tab.asleep", { count: asleep })].filter(Boolean).join("\n"),
        () => togglePanel("overview"),
        { ...opens("overview", "overview-button"), class: "find-all" },
      ),
    place("bookmarks", "star", t("newtab.bookmarks"), () => openPanel("bookmarks", { anchor: "dock-bookmarks" }), {
      ...opens("bookmarks", "dock-bookmarks"),
    }),
    place("reopen", "reopen", t("action.reopen-tab"), run("reopen-tab"), { disabled: !state.tabs.canReopen }),
    place("settings", isHere ? "gear-fill" : "gear", t("settings.title"), run("settings"), {
      "data-news": Boolean(state.update?.version),
      "aria-current": isHere && "page",
    }),
  );
}

function footer(isCollapsed) {
  const count = state.tabs.list.filter(isAsleep).length;
  const settings = iconButton("gear", t("settings.title"), run("settings"), {
    "data-news": Boolean(state.update?.version),
    "aria-current": state.page?.kind === "settings" && "page",
  });
  if (isCollapsed) return h("div", { class: "column-foot", key: "foot" }, settings);
  if (isSimple()) return dock(count);
  return h(
    "div",
    { class: "column-foot", key: "foot" },
    h("p", {}, count > 0 && [icon("moon"), h("span", {}, t("tab.asleep", { count }))]),
    iconButton("reopen", t("action.reopen-tab"), run("reopen-tab"), { disabled: !state.tabs.canReopen }),
    settings,
  );
}

function possibleGroups() {
  const { possible } = state.tabs;
  if (!possible) return null;
  const answer = (action) => () => send("group", { action });
  return h(
    "div",
    { class: "possible", role: "status", key: "possible" },
    h("p", {}, t("possible.offer", { tabs: possible.tabs, count: possible.groups })),
    iconButton("x", t("close"), answer("leave")),
    button(t("possible.make"), answer("tidy")),
  );
}

export function column() {
  const isCollapsed = isColumnNarrow();
  const { pins } = state.tabs;
  const label = t("tab.new");
  return h(
    "aside",
    { class: `sidebar ${isCollapsed ? "is-collapsed" : ""}`, key: "sidebar" },
    finder(isCollapsed),
    pins.length > 0 && h("div", { class: "pins", role: "toolbar", "aria-label": t("pin.list"), key: "pins" }, pins.map(pinTile)),
    h(
      "div",
      { class: "tabs", role: "tablist", "aria-label": t("tab.list"), "aria-orientation": "vertical", key: "tabs" },
      groupsAndTabs(isCollapsed),
      h(
        "button",
        { type: "button", class: "new-tab", title: `${label} (Ctrl T)`, "aria-label": label, key: "new-tab", onclick: run("new-tab") },
        icon("plus"),
        !isCollapsed && [h("span", {}, label), h("kbd", {}, "Ctrl T")],
      ),
    ),
    possibleGroups(),
    footer(isCollapsed),
  );
}

