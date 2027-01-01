// Settings: a first page with what nearly everybody looks for, and a page for each subject.

import { analysisSection } from "./analysis.js";
import { mayMove } from "./art.js";
import { change, send, state, view } from "./bridge.js";
import { h, render } from "./dom.js";
import { t } from "./i18n.js";
import { importSection } from "./importing.js";
import { isSimple } from "./look.js";
import { icon } from "./parts.js";
import { aboutPage } from "./settings/about.js";
import { advancedPage } from "./settings/advanced.js";
import { extensionsPage } from "./settings/extensions.js";
import { homePage, PARENTS, settingsSide } from "./settings/home.js";
import { lookPage } from "./settings/look.js";
import { passwordButtons, passwordsPage } from "./settings/passwords.js";
import { privacyPage } from "./settings/privacy.js";
import { folderRow, group, switchRow } from "./settings/rows.js";
import { tabsPage } from "./settings/tabs.js";
import { siteLists } from "./sites.js";

const downloadsPage = () => [
  h(
    "section",
    { class: "rows", key: "downloads" },
    folderRow(),
    switchRow("ask", t("settings.ask"), "askDownloadFolder", { symbol: "question", detail: t("settings.ask-detail") }),
  ),
  group("analysis", analysisSection()),
];

const PAGES = {
  look: lookPage,
  tabs: tabsPage,
  privacy: privacyPage,
  sites: () => h("section", { class: "rows", key: "sites" }, siteLists()),
  passwords: passwordsPage,
  downloads: downloadsPage,
  extensions: extensionsPage,
  moving: () => h("section", { class: "rows", key: "moving" }, importSection()),
  advanced: advancedPage,
  about: aboutPage,
};

/** What the rest of Brume can ask for, and that is only a group in a page. */
const GROUPS = { analysis: "downloads", memory: "advanced", mullvad: "advanced", filters: "advanced", bookmarks: "tabs" };

export function openSection(name, title) {
  change({ wantedSection: name, wantedTitle: title });
  if (state.page?.kind !== "settings") send("run", { action: "settings" });
}

/** The page may have to be drawn first. */
export function goToWantedSection() {
  if (state.page?.kind !== "settings") return;
  const name = view.wantedSection ?? null;
  view.wantedSection = null;
  showPage(name);
}

/** `null` asks for nothing: a new tab of settings shows its first page, which is `home`, and the others stay where they are. */
function showPage(name) {
  const { tab } = state.page;
  const isNew = view.settingsTab !== tab;
  if (!isNew && name === null) return;
  const page = GROUPS[name] ?? (name === "home" ? null : name);
  if (isNew) ways = { back: [], forward: [] };
  else if (page !== view.section) ways = { back: [...ways.back, view.section], forward: [] };
  change({ settingsTab: tab });
  goTo(page, GROUPS[name] && name);
  const title = view.wantedTitle;
  view.wantedTitle = null;
  if (title) queueMicrotask(() => showChoice(title));
  if (page === null) setTimeout(drawAhead, AFTER_ENTRANCE);
}

/** What was searched can be far down in its page: it comes to the middle, and shines once. */
function showChoice(title) {
  const names = [...document.querySelectorAll(".settings-body :is(label, span, h2, h3, button)")];
  const name = names.find((one) => one.textContent.trim() === title);
  if (!name) return;
  name.scrollIntoView({ block: "center" });
  const shone = name.closest(".rows > *") ?? name;
  shone.classList.add("is-found");
  shone.addEventListener("animationend", () => shone.classList.remove("is-found"), { once: true });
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

/** The keyboard starts at the title of the page, or of the group of lines that was asked for. */
function goTo(section, group = null) {
  change({ section, search: "", news: false });
  send("settings-ways", { back: ways.back.length > 0, forward: ways.forward.length > 0 });
  queueMicrotask(() => {
    const title = document.querySelector(group ? `#section-${group}` : ".settings-body h1");
    // The parts are above this title when there is no place beside it.
    title?.focus({ preventScroll: true });
    if (group) title?.scrollIntoView();
  });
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

export function goHome() {
  if (!view.section) return;
  ways = { back: [...ways.back, view.section], forward: [] };
  goTo(null);
}

export function settingsPage() {
  const section = view.section ?? null;
  return h(
    "div",
    { class: `settings-page is-${section ?? "home"}`, key: section ?? "home", tabindex: "-1" },
    isSimple() && settingsSide(),
    h("div", { class: "settings-body" }, section ? [sectionHead(section), PAGES[section]()] : homePage()),
  );
}

const crumb = (page, onclick) =>
  h("button", { type: "button", onclick, key: page }, t(page === "home" ? "settings.title" : `settings.${page}`), icon("caret-right"));

function sectionHead(section) {
  const parent = PARENTS[section];
  return h(
    "header",
    { class: "settings-head", key: "head" },
    h(
      "h1",
      { tabindex: "-1" },
      crumb("home", goHome),
      parent && crumb(parent, () => openSection(parent)),
      h("span", {}, t(`settings.${section}`)),
    ),
    section === "passwords" && passwordButtons(),
  );
}
