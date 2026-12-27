// First page of the settings: the state of each part, and a search among all the choices.

import { change, setting, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, language, t } from "../i18n.js";
import { button, folders, icon } from "../parts.js";
import { openSection } from "../settings.js";
import { accentName, place } from "./look.js";
import { guardSwitch } from "./privacy.js";

const plain = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** What each page says of itself on its card. */
const STATES = {
  look: () => [t(`style.${state.settings.style}`), t(`theme.${state.settings.theme}`), accentName()].join(", "),
  tabs: () => {
    const { groups } = state.tabs;
    return groups.length ? `${t(`place.${place()}`)}, ${t("home.groups", { count: groups.length })}` : t(`place.${place()}`);
  },
  privacy: () => {
    const { blocker, holdTyped, isolateFiles, forgetSites, httpsOnly, cleanLinks } = state.settings;
    const ofWindows = isLinux() ? [] : [holdTyped, forgetSites];
    const off = [blocker, isolateFiles, httpsOnly, cleanLinks, ...ofWindows].filter((isOn) => !isOn).length;
    return off ? t("home.protections-off", { count: off }) : t("home.all-on");
  },
  sites: () => {
    const { keptSites, unblockedSites, httpSites, turboSites, veiledSites, permissions } = state.settings;
    const sites = new Set([keptSites, unblockedSites, httpSites, turboSites, veiledSites, Object.keys(permissions)].flat());
    return sites.size ? t("home.sites", { count: sites.size }) : t("home.no-site");
  },
  passwords: () => {
    const count = state.vault.logins.length;
    return count ? t("home.logins", { count }) : t("home.no-login");
  },
  downloads: () => t("home.folder", { name: (state.settings.downloadFolder ?? "").split(/[\\/]/).filter(Boolean).at(-1) ?? "" }),
  memory: () => t(`memory.${state.settings.memorySaver}`),
  mullvad: () => t(state.settings.mullvad ? "home.on" : "home.off"),
  bookmarks: () => {
    const named = [...folders().keys()].filter(Boolean).length;
    const count = t("home.bookmarks", { count: state.bookmarks.length });
    return named ? `${count}, ${t("home.folders", { count: named })}` : count;
  },
  moving: () => t("home.moving"),
  system: () => t(`language.${language() === "fr" ? "french" : "english"}`),
  about: () => {
    const version = state.update?.version;
    return version ? t("update.waiting", { version }) : t("home.about");
  },
};

const ICONS = {
  look: "brush",
  tabs: "tabs",
  privacy: "privacy",
  sites: "tunnel",
  passwords: "keys",
  downloads: "download",
  memory: "gauge",
  mullvad: "mullvad",
  bookmarks: "book",
  moving: "sync",
  system: "laptop",
  about: "question",
};

/** What the search knows: the page of each choice, and the texts that name it. */
const CHOICES = [
  ["look", "settings.style"],
  ["look", "settings.accent"],
  ["look", "settings.theme"],
  ["look", "settings.place"],
  ["look", "settings.tab-height", "settings.tab-height-detail"],
  ["look", "settings.bar-buttons"],
  ["look", "settings.cells"],
  ["look", "settings.letters"],
  ["look", "settings.site-icons"],
  ["tabs", "settings.offer-groups", "settings.offer-groups-detail"],
  ["tabs", "settings.close-forgotten", "settings.close-forgotten-detail"],
  ["tabs", "settings.offer-open-tab", "settings.offer-open-tab-detail"],
  ["tabs", "settings.hover-preview", "settings.hover-preview-detail"],
  ["tabs", "settings.keep-groups", "settings.keep-groups-detail"],
  ["look", "settings.backdrop", "settings.backdrop-detail"],
  ["look", "settings.fast-bars", "settings.fast-bars-detail"],
  ["tabs", "settings.memory-saver"],
  ["tabs", "sites.awake", "sites.awake-detail"],
  ["privacy", "settings.blocker", "settings.blocker-detail"],
  ["privacy", "filters.title"],
  ["privacy", "settings.https", "settings.https-detail"],
  ["privacy", "settings.links", "settings.links-detail"],
  ["privacy", "settings.erase", "settings.erase-detail"],
  ["sites", "sites.kept", "sites.kept-detail"],
  ["sites", "sites.unblocked", "sites.unblocked-detail"],
  ["sites", "sites.http", "sites.http-detail"],
  ["sites", "sites.turbo", "sites.turbo-detail"],
  ["sites", "sites.veiled", "sites.veiled-detail"],
  ["sites", "site.permissions", "sites.permissions-detail"],
  ["passwords", "vault.title", "vault.add"],
  ["downloads", "settings.folder"],
  ["downloads", "settings.ask", "settings.ask-detail"],
  ["downloads", "settings.analysis"],
  ["mullvad", "mullvad.title", "mullvad.detail"],
  ["mullvad", "mullvad.proxy"],
  ["bookmarks", "settings.bookmarks-file", "settings.bookmarks-detail"],
  ["moving", "import.title", "import.detail"],
  ["system", "settings.language", "settings.language-detail"],
  ["about", "settings.about", "about.licences"],
];

function card(name) {
  return h(
    "button",
    { type: "button", class: "home-card", "data-part": name, key: name, onclick: () => openSection(name) },
    icon(`color-${ICONS[name]}`),
    h("span", {}, h("b", {}, t(`settings.${name}`)), h("small", {}, STATES[name]())),
    icon("caret-right"),
  );
}

function quick(name, symbol, isOn) {
  return h(
    "section",
    { class: `home-quick ${isOn ? "" : "is-off"}`, "data-part": name, key: name },
    icon(symbol),
    h("div", {}, h("b", {}, t(`guard.${name}`)), h("small", {}, t(isOn ? `guard.${name}-short` : `guard.${name}-off-short`))),
    guardSwitch(name, `quick-${name}`),
  );
}

function found(text) {
  const words = plain(text).split(/\s+/).filter(Boolean);
  return CHOICES.filter(([page, ...texts]) => {
    const known = plain([t(`settings.${page}`), ...texts.map((name) => t(name))].join(" "));
    return words.every((word) => known.includes(word));
  });
}

function results(text) {
  const list = found(text);
  if (!list.length) return h("p", { class: "home-nothing", role: "status", key: "nothing" }, t("home.nothing"));
  return h(
    "ul",
    { class: "home-results", key: "results" },
    list.map(([page, title]) =>
      h(
        "li",
        { key: title },
        h(
          "button",
          { type: "button", class: "home-card", onclick: () => openSection(page) },
          icon(`color-${ICONS[page]}`),
          h("span", {}, h("b", {}, t(title)), h("small", {}, t(`settings.${page}`))),
          icon("caret-right"),
        ),
      ),
    ),
  );
}

function news() {
  const isOpen = Boolean(view.news);
  return [
    h(
      "section",
      { class: "home-brume", key: "brume" },
      h("img", { src: "art/logo.png", alt: "" }),
      h("div", {}, h("h2", {}, `Brume ${state.settings.version}`), h("p", {}, t("home.brume"))),
      button([icon("info"), t("home.news")], () => change({ news: !isOpen }), { "aria-expanded": isOpen }),
    ),
    isOpen &&
      h(
        "ul",
        { class: "home-news", key: "news" },
        [1, 2, 3, 4].map((index) => h("li", { key: index }, icon("done"), t(`news.${index}`))),
      ),
  ];
}

export function homePage() {
  const { search: text = "" } = view;
  return [
    h(
      "header",
      { class: "settings-head", key: "head" },
      h("h1", { tabindex: "-1" }, t("settings.title")),
      h(
        "label",
        { class: "small-search" },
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
            if (first) openSection(first[0]);
          },
        }),
      ),
    ),
    text.trim()
      ? results(text)
      : [
          news(),
          h("h2", { key: "protection" }, t("home.protection")),
          h(
            "div",
            { class: "home-cards", key: "quick" },
            quick("block", "color-shield", state.settings.blocker),
            !isLinux() && quick("hold", "color-lock", state.settings.holdTyped),
            quick("forget", "color-forget", state.settings.forgetSites),
          ),
          h("h2", { key: "all" }, t("home.all")),
          h("div", { class: "home-cards", key: "cards" }, Object.keys(STATES).map(card)),
        ],
  ];
}
