// The parts of the settings, the search among all the choices, and the first page.

import { change, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, t } from "../i18n.js";
import { isSimple } from "../look.js";
import { icon } from "../parts.js";
import { goHome, openSection } from "../settings.js";
import { essentials } from "./essentials.js";
import { countOff } from "./privacy.js";
import { found } from "./search.js";

/** The pages that are not in the list of the parts, and the one that leads to them. */
export const PARENTS = { sites: "privacy", moving: "tabs" };

/** The icon of each part, in the simple style and in cells. */
const ICONS = {
  home: ["gear-fill", "color-gear"],
  look: ["brush-fill", "color-brush"],
  tabs: ["tabs-fill", "color-tabs"],
  privacy: ["shield-fill", "color-privacy"],
  passwords: ["key-fill", "color-keys"],
  downloads: ["download-fill", "color-download"],
  extensions: ["puzzle-piece-fill", "color-link"],
  advanced: ["gauge-fill", "color-gauge"],
  about: ["info-fill", "color-question"],
};

/** What is news for the user is said instead of what a part holds. */
const NEWS = {
  privacy() {
    const count = countOff();
    return count ? t("home.protections-off", { count }) : null;
  },
  passwords() {
    const count = state.vault.logins.length;
    return count ? t("home.logins", { count }) : null;
  },
  extensions() {
    const count = state.extensions.length;
    return count ? t("home.extensions", { count }) : null;
  },
  about() {
    const version = state.update?.version;
    return version ? t("update.waiting", { version }) : null;
  },
};

const partIcon = (name) => h("i", { class: "part-icon", "data-part": name }, icon(ICONS[name][isSimple() ? 0 : 1]));

function card(name) {
  const section = view.section ?? "home";
  return h(
    "button",
    {
      type: "button",
      class: "home-card",
      "data-part": name,
      "aria-current": [section, PARENTS[section]].includes(name) && "page",
      key: name,
      onclick: () => (name === "home" ? goHome() : openSection(name)),
    },
    partIcon(name),
    h("span", {}, h("b", {}, t(`settings.${name}`)), h("small", {}, NEWS[name]?.() ?? t(`hint.${name}`))),
  );
}

/** In cells, the first page is around the cards. */
const isThere = (name) => name !== "home" || isSimple();

const cards = () => h("div", { class: "home-cards", key: "cards" }, Object.keys(ICONS).filter(isThere).map(card));

const open = ({ page, name }) => openSection(page, t(name));

function results(text) {
  const list = found(text);
  if (!list.length) return h("p", { class: "home-nothing", role: "status", key: "nothing" }, t("home.nothing"));
  return h(
    "ul",
    { class: "home-results", key: "results" },
    list.map((one) => {
      const parent = PARENTS[one.page];
      const path = [parent, one.page].filter(Boolean).map((page) => t(`settings.${page}`));
      return h(
        "li",
        { key: one.name },
        h(
          "button",
          { type: "button", class: "home-card", onclick: () => open(one) },
          partIcon(parent ?? one.page),
          h("span", {}, h("b", {}, t(one.name)), h("small", {}, path.join(" › "))),
        ),
      );
    }),
  );
}

function searchField() {
  const { search: text = "" } = view;
  return h(
    "label",
    { class: "small-search", key: "search" },
    icon("magnifying-glass"),
    h("input", {
      type: "text",
      class: "field-text",
      spellcheck: "false",
      placeholder: t("home.search"),
      "aria-label": t("home.search"),
      value: text,
      oninput: (event) => change({ search: event.target.value }),
      onkeydown: (event) => {
        const [first] = event.key === "Enter" && text.trim() ? found(text) : [];
        if (first) open(first);
      },
    }),
  );
}

/** In the simple style, the parts stay beside the page that is shown. */
export function settingsSide() {
  const { section, search: text = "" } = view;
  const title = t("settings.title");
  return h(
    "nav",
    { class: "settings-side", "aria-label": t("home.all"), key: "side" },
    h(
      "header",
      { class: "settings-head", key: "head" },
      h("h1", {}, section ? h("button", { type: "button", onclick: goHome }, title) : title),
      searchField(),
    ),
    text.trim() ? results(text) : cards(),
  );
}

export function homePage() {
  const { search: text = "" } = view;
  const head = (title, ...others) => h("header", { class: "settings-head", key: "head" }, h("h1", { tabindex: "-1" }, t(title)), others);
  if (isSimple()) return [head("settings.home"), essentials()];
  return [
    head("settings.title", searchField()),
    text.trim() ? results(text) : [cards(), h("h2", { key: "essentials-title" }, t("settings.home")), essentials()],
  ];
}
