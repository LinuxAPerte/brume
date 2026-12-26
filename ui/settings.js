// Settings: a first page, and a page for each subject.

import { analysisSection } from "./analysis.js";
import { change, send, setting, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { isLinux, t } from "./i18n.js";
import { importSection } from "./importing.js";
import { mullvadSwitch } from "./mullvad.js";
import { icon } from "./parts.js";
import { homePage } from "./settings/home.js";
import { lookPage, placeChoice } from "./settings/look.js";
import { passwordButtons, passwordsPage } from "./settings/passwords.js";
import { chips, privacyPage, row } from "./settings/privacy.js";
import { about, bookmarks, choiceRow, downloads, forgottenRow, memory, memoryRow, proxyForm, switchRow } from "./settings/rows.js";
import { siteLists } from "./sites.js";
import { updateRow } from "./updates.js";

const languageRow = () =>
  choiceRow(
    "language",
    t("settings.language"),
    t("settings.language-detail"),
    state.settings.language,
    ["system", "french", "english"],
    (value) => setting("language", value),
    { row: "globe" },
  );

const mullvad = () => [mullvadSwitch("mullvad-switch", "tunnel"), proxyForm()];

const rows = (...content) => h("section", { class: "rows" }, content);

function tabsPage() {
  const { awakeSites } = state.settings;
  return [
    placeChoice(),
    h("h2", { key: "tidy" }, t("settings.tidy")),
    h(
      "section",
      { class: "rows", key: "groups" },
      switchRow("offer-groups", t("settings.offer-groups"), t("settings.offer-groups-detail"), "offerGroups", "offer"),
      switchRow("offer-open-tab", t("settings.offer-open-tab"), t("settings.offer-open-tab-detail"), "offerOpenTab", "copy"),
      switchRow("hover-preview", t("settings.hover-preview"), t("settings.hover-preview-detail"), "hoverPreview", "hover"),
      // The groups need a safe place, which Linux does not give yet.
      !isLinux() &&
        switchRow("keep-groups", t("settings.keep-groups"), t("settings.keep-groups-detail"), "keepGroups", "group"),
    ),
    h("h2", { key: "forgotten" }, t("settings.forgotten")),
    h(
      "section",
      { class: "rows", key: "sleep" },
      memoryRow(),
      forgottenRow(),
      row("speaker-high", t("sites.awake"), t("sites.awake-detail"), chips(awakeSites, "memory")),
    ),
  ];
}

const PAGES = {
  look: lookPage,
  tabs: tabsPage,
  privacy: privacyPage,
  sites: () => rows(siteLists()),
  passwords: passwordsPage,
  downloads: () => [
    h("section", { class: "rows", key: "downloads" }, downloads()),
    h("h2", { key: "title", id: "section-analysis", tabindex: "-1" }, t("settings.analysis")),
    h("section", { class: "rows", key: "analysis" }, analysisSection()),
  ],
  memory: () => rows(memory()),
  mullvad: () => rows(mullvadSwitch("mullvad-switch", "tunnel"), proxyForm()),
  bookmarks: () => rows(bookmarks()),
  moving: () => rows(importSection()),
  system: () => rows(languageRow()),
  about: () => rows(about(), updateRow()),
};

export function openSection(name) {
  change({ wantedSection: name });
  if (state.page?.kind !== "settings") send("run", { action: "settings" });
}

/** The page may have to be drawn first. */
export function goToWantedSection() {
  if (state.page?.kind !== "settings") return;
  const name = view.wantedSection ?? null;
  view.wantedSection = null;
  showPage(name);
}

/** `null` is the first page, which a new tab of settings shows. */
function showPage(name) {
  const { tab } = state.page;
  if (name === null && view.settingsTab === tab) return;
  const page = name === "analysis" ? "downloads" : name;
  change({ settingsTab: tab, section: page, search: "", news: false });
  queueMicrotask(() => {
    document.querySelector(name === "analysis" ? "#section-analysis" : ".settings-page h1")?.focus();
  });
}

export function settingsPage() {
  const { section } = view;
  if (!section) return h("div", { class: "settings-page", key: "home", tabindex: "-1" }, h("div", { class: "settings-body" }, homePage()));
  return h(
    "div",
    { class: `settings-page is-${section}`, key: section, tabindex: "-1" },
    h(
      "div",
      { class: "settings-body" },
      h(
        "header",
        { class: "settings-head", key: "head" },
        h(
          "h1",
          { tabindex: "-1" },
          h("button", { type: "button", onclick: () => change({ section: null }) }, t("settings.title")),
          icon("caret-right"),
          h("span", {}, t(`settings.${section}`)),
        ),
        section === "passwords" && passwordButtons(),
      ),
      PAGES[section](),
    ),
  );
}
