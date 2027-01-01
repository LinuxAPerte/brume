// The tabs, their groups, and the bookmarks.

import { send, setting, state } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, t } from "../i18n.js";
import { isSimple } from "../look.js";
import { button } from "../parts.js";
import { pictureChoice } from "./look.js";
import { choice, comingRow, group, heading, line, list, reopenRow, switchRow } from "./rows.js";

const PLACES = ["side", "narrow", "top"];

function place() {
  const { tabLayout, sidebarCollapsed } = state.settings;
  if (tabLayout === "horizontal") return "top";
  return sidebarCollapsed ? "narrow" : "side";
}

function putTabs(name) {
  setting("tabLayout", name === "top" ? "horizontal" : "vertical");
  if (name !== "top") setting("sidebarCollapsed", name === "narrow");
}

/** Of the tabs in this place, in the present style. */
const placeName = (name) => state.settings.style + (name === "side" ? "" : `-${name}`);

function heightRow() {
  const { tabHeight } = state.settings;
  const show = (event) => document.documentElement.style.setProperty("--tab-height", `${event.target.value}px`);
  const control = h("input", {
    type: "range",
    id: "tab-height",
    min: "28",
    max: "44",
    step: "2",
    value: String(tabHeight),
    vars: { "--part": String((tabHeight - 28) / 16) },
    oninput: show,
    onchange: (event) => setting("tabHeight", Number(event.target.value)),
  });
  return line("tab-height", t("settings.tab-height"), control, { symbol: "spacing", detail: t("settings.tab-height-detail") });
}

function forgottenRow() {
  const control = list("forgotten", state.settings.closeForgotten, ["never", "day", "week", "month"], (value) => setting("closeForgotten", value));
  return line("forgotten", t("settings.close-forgotten"), control, {
    symbol: "clock",
    detail: t("settings.close-forgotten-detail"),
    more: t("settings.close-forgotten-more"),
  });
}

function bookmarksBarRows() {
  const { bookmarksBar, fastBars } = state.settings;
  const title = t("settings.bookmarks-bar");
  if (fastBars && isSimple()) return line("bookmarks-bar", title, null, { symbol: "bookmarks", detail: t("settings.bookmarks-bar-fast") });
  const control = choice("bookmarks-bar", bookmarksBar, ["always", "new-tab", "never"], (value) => setting("bookmarksBar", value));
  return [
    line("bookmarks-bar", title, control, { symbol: "bookmarks", detail: t("settings.bookmarks-bar-detail") }),
    bookmarksBar !== "never" && switchRow("bookmark-names", t("settings.bookmark-names"), "bookmarkNames", { symbol: "eye" }),
  ];
}

function bookmarksFileRow() {
  const describe = { "aria-describedby": "bookmarks-file-label" };
  const buttons = h(
    "div",
    { class: "button-pair" },
    button(t("settings.import"), () => send("import-bookmarks"), describe),
    button(t("settings.export"), () => send("export-bookmarks"), { ...describe, disabled: !state.bookmarks.length }),
  );
  return line("bookmarks-file", t("settings.bookmarks-file"), buttons, { symbol: "file", detail: t("settings.bookmarks-detail") });
}

export function tabsPage() {
  // The addresses need a safe place, which not every Linux gives.
  const { canKeep } = state.settings;
  return [
    heading("place"),
    pictureChoice("place", PLACES, place(), putTabs, placeName),
    group(
      "every-day",
      heightRow(),
      switchRow("hover-preview", t("settings.hover-preview"), "hoverPreview", { symbol: "hover", detail: t("settings.hover-preview-detail") }),
      switchRow("offer-open-tab", t("settings.offer-open-tab"), "offerOpenTab", { symbol: "copy", detail: t("settings.offer-open-tab-detail") }),
      canKeep && reopenRow(),
      canKeep &&
        switchRow("offer-reopen", t("settings.offer-reopen"), "offerReopen", {
          symbol: "tabs",
          detail: t("settings.offer-reopen-detail"),
          more: t("settings.offer-reopen-more"),
        }),
      forgottenRow(),
    ),
    group(
      "groups",
      switchRow("offer-groups", t("settings.offer-groups"), "offerGroups", { symbol: "offer", detail: t("settings.offer-groups-detail") }),
      !isLinux() &&
        switchRow("keep-groups", t("settings.keep-groups"), "keepGroups", {
          symbol: "group",
          detail: t("settings.keep-groups-detail"),
          more: t("settings.keep-groups-more"),
        }),
    ),
    group("bookmarks", bookmarksBarRows(), comingRow(), bookmarksFileRow()),
  ];
}
