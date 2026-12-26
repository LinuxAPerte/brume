// Settings: one long page in the style in cells, and a page for each subject in the simple one.

import { analysisSection } from "./analysis.js";
import { change, send, setting, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { isLinux, t } from "./i18n.js";
import { importSection } from "./importing.js";
import { isSimple } from "./look.js";
import { mullvadSwitch } from "./mullvad.js";
import { icon } from "./parts.js";
import { homePage } from "./settings/home.js";
import { look, lookPage, placeChoice } from "./settings/look.js";
import { passwordButtons, passwordsPage } from "./settings/passwords.js";
import { chips, privacyPage, row } from "./settings/privacy.js";
import { about, bookmarks, choiceRow, downloads, memory, memoryRow, privacy, proxyForm, switchRow } from "./settings/rows.js";
import { siteLists } from "./sites.js";
import { updateRow } from "./updates.js";
import { vaultSection } from "./vault.js";

const SECTIONS = [
  "look",
  "privacy",
  "sites",
  "memory",
  "passwords",
  "moving",
  "mullvad",
  "downloads",
  "analysis",
  "bookmarks",
  "about",
];

const ICONS = {
  look: "image",
  privacy: "shield-check",
  sites: "cookie",
  memory: "clock",
  passwords: "key",
  moving: "suitcase",
  mullvad: "tunnel",
  downloads: "download-simple",
  analysis: "file-magnifying-glass",
  bookmarks: "star",
  about: "mist",
};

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

const CONTENT = {
  look: () => look(languageRow()),
  privacy,
  sites: siteLists,
  memory,
  passwords: vaultSection,
  moving: importSection,
  mullvad,
  downloads,
  analysis: analysisSection,
  bookmarks,
  about: () => [about(), updateRow()],
};

const rows = (...content) => h("section", { class: "rows" }, content);

function tabsPage() {
  const { awakeSites } = state.settings;
  return [
    placeChoice(),
    h("h2", { key: "tidy" }, t("settings.tidy")),
    h(
      "section",
      { class: "rows", key: "groups" },
      switchRow("offer-groups", t("settings.offer-groups"), t("settings.offer-groups-detail"), "offerGroups", "group"),
      switchRow("offer-open-tab", t("settings.offer-open-tab"), t("settings.offer-open-tab-detail"), "offerOpenTab", "copy"),
      switchRow("hover-preview", t("settings.hover-preview"), t("settings.hover-preview-detail"), "hoverPreview", "eye"),
      // The groups need a safe place, which Linux does not give yet.
      !isLinux() &&
        switchRow("keep-groups", t("settings.keep-groups"), t("settings.keep-groups-detail"), "keepGroups", "group"),
    ),
    h("h2", { key: "forgotten" }, t("settings.forgotten")),
    h(
      "section",
      { class: "rows", key: "sleep" },
      memoryRow(),
      row("speaker-high", t("sites.awake"), t("sites.awake-detail"), chips(awakeSites, "memory")),
    ),
  ];
}

/** The pages of the simple style that are not only the section of the other one. */
const PAGES = {
  look: lookPage,
  tabs: tabsPage,
  privacy: privacyPage,
  passwords: passwordsPage,
  downloads: () => [
    h("section", { class: "rows", key: "downloads" }, downloads()),
    h("h2", { key: "title", id: "section-analysis", tabindex: "-1" }, t("settings.analysis")),
    h("section", { class: "rows", key: "analysis" }, analysisSection()),
  ],
  system: () => rows(languageRow()),
};

/** Names in the index the section that is read. In a narrow window, the index has to scroll to it. */
function markSection(section) {
  change({ section });
  const index = document.querySelector(".settings-index");
  const name = index.children[SECTIONS.indexOf(section)];
  index.scrollLeft = name.offsetLeft - (index.clientWidth - name.offsetWidth) / 2;
}

function goTo(name) {
  const section = document.getElementById(`section-${name}`);
  section.scrollIntoView();
  section.querySelector("h2").focus({ preventScroll: true });
  // The last sections cannot reach the top.
  queueMicrotask(() => markSection(name));
}

export function openSection(name) {
  change({ wantedSection: name });
  if (state.page?.kind !== "settings") send("run", { action: "settings" });
}

/** The page may have to be drawn first. */
export function goToWantedSection() {
  if (state.page?.kind !== "settings") return;
  const name = view.wantedSection ?? null;
  view.wantedSection = null;
  if (isSimple()) showPage(name);
  else if (name) goTo(name);
}

/** `null` is the first page, which a new tab of settings shows. */
function showPage(name) {
  const { tab } = state.page;
  if (name === null && view.settingsTab === tab) return;
  // A page of the other style that has no page of its own.
  const page = name === "analysis" ? "downloads" : name;
  change({ settingsTab: tab, section: page, search: "", news: false });
  queueMicrotask(() => {
    document.querySelector(name === "analysis" ? "#section-analysis" : ".settings-page h1")?.focus();
  });
}

function onscroll(event) {
  const page = event.currentTarget;
  const isAtEnd = page.scrollTop + page.clientHeight >= page.scrollHeight - 4;
  const passed = SECTIONS.filter((name) => {
    const top = document.getElementById(`section-${name}`).getBoundingClientRect().top;
    return top - page.getBoundingClientRect().top < 120;
  });
  const section = isAtEnd ? SECTIONS.at(-1) : (passed.at(-1) ?? SECTIONS[0]);
  if (section !== view.section) markSection(section);
}

function simplePage() {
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
      PAGES[section] ? PAGES[section]() : rows(CONTENT[section]()),
    ),
  );
}

export function settingsPage() {
  if (isSimple()) return simplePage();
  const current = SECTIONS.includes(view.section) ? view.section : SECTIONS[0];
  return h(
    "div",
    { class: "settings-page", key: "settings", onscroll, tabindex: "-1" },
    h(
      "nav",
      { class: "settings-index", "aria-label": t("settings.index") },
      SECTIONS.map((name) =>
        h(
          "button",
          {
            type: "button",
            "aria-current": name === current ? "true" : null,
            key: name,
            onclick: () => goTo(name),
          },
          icon(ICONS[name]),
          h("span", { class: "steady", "data-text": t(`settings.${name}`) }, t(`settings.${name}`)),
        ),
      ),
    ),
    h(
      "div",
      { class: "settings-content" },
      h("h1", {}, t("settings.title")),
      SECTIONS.map((name) =>
        h(
          "section",
          { id: `section-${name}`, key: name },
          h("h2", { tabindex: "-1" }, t(`settings.${name}`)),
          CONTENT[name](),
        ),
      ),
    ),
  );
}
