// Settings: a first page, and a page for each subject.

import { analysisSection } from "./analysis.js";
import { mayMove } from "./art.js";
import { change, send, setting, state, view } from "./bridge.js";
import { h, render } from "./dom.js";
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
  const page = name === "analysis" ? "downloads" : name;
  if (view.settingsTab !== tab) ways = { back: [], forward: [] };
  else if (page === null) return;
  else if (page !== view.section) ways = { back: [...ways.back, view.section], forward: [] };
  change({ settingsTab: tab });
  goTo(page, name === "analysis" ? "#section-analysis" : undefined);
  if (page === null) setTimeout(drawAhead, AFTER_ENTRANCE);
}

const AFTER_ENTRANCE = 250;
let isDrawnAhead = false;

/**
 * The graphics card prepares what it draws for the first time. The page with the most to prepare stood still for 200 ms
 * as it opened: it is drawn once before, too faint to be seen, piece after piece so that nothing else stands still.
 */
async function drawAhead() {
  if (isDrawnAhead || view.section || state.page?.kind !== "settings" || !mayMove()) return;
  isDrawnAhead = true;
  const box = document.createElement("div");
  box.className = "drawn-ahead settings-page is-look";
  box.inert = true;
  box.ariaHidden = "true";
  render(box, [h("div", { class: "settings-body" }, lookPage())]);
  for (const input of box.querySelectorAll("input")) input.removeAttribute("name");
  const parts = [...box.querySelectorAll(".look-page > div > *, .picture-choice, .accents > *, .rows > *")];
  for (const part of parts) part.style.display = "none";
  document.body.append(box);
  const frame = () => new Promise(requestAnimationFrame);
  for (const part of parts) {
    if (view.section || state.page?.kind !== "settings") break;
    part.style.display = "";
    await Promise.all([...part.querySelectorAll("img")].map((image) => image.decode().catch(() => {})));
    for (let count = 0; count < 3; count++) await frame();
  }
  box.remove();
}

/** The pages of the settings around the one that is shown, from the oldest. */
let ways = { back: [], forward: [] };

function goTo(section, focused = ".settings-page h1") {
  change({ section, search: "", news: false });
  send("settings-ways", { back: ways.back.length > 0, forward: ways.forward.length > 0 });
  queueMicrotask(() => document.querySelector(focused)?.focus());
}

/** The arrows of the bar, in the settings. */
export function travel({ isBack }) {
  const { back, forward } = ways;
  const next = isBack ? back.at(-1) : forward[0];
  if (next === undefined) return;
  ways = isBack
    ? { back: back.slice(0, -1), forward: [view.section, ...forward] }
    : { back: [...back, view.section], forward: forward.slice(1) };
  goTo(next);
}

/** The first page, from the title of another one. */
function goHome() {
  ways = { back: [...ways.back, view.section], forward: [] };
  goTo(null);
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
          h("button", { type: "button", onclick: goHome }, t("settings.title")),
          icon("caret-right"),
          h("span", {}, t(`settings.${section}`)),
        ),
        section === "passwords" && passwordButtons(),
      ),
      PAGES[section](),
    ),
  );
}
