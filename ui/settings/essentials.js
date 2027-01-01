// The first page of the settings: the choices that nearly everybody looks for.

import { change, send, setting, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, t } from "../i18n.js";
import { icon } from "../parts.js";
import { reveal } from "../reveal.js";
import { themeRow } from "./look.js";
import { guardRow } from "./privacy.js";
import { actionRow, choice, comingRow, folderRow, line, list, reopenRow } from "./rows.js";

const ENGINES = ["duck-duck-go", "brave", "qwant", "startpage", "ecosia", "mojeek", "google", "bing", "own"];

/** Only for an installed Brume: the system does not know another one. */
function defaultBrowserRow() {
  const { defaultBrowser } = state.settings;
  if (defaultBrowser === null) return null;
  const title = t("settings.default-browser");
  if (!defaultBrowser) {
    const detail = t("settings.default-browser-detail");
    return actionRow("default-browser", title, t("settings.default-browser-choose"), () => send("choose-browser"), { symbol: "browser", detail });
  }
  const done = h("span", { class: "always" }, icon("done"), t("settings.default-browser-done"));
  return line("default-browser", title, done, { symbol: "browser", detail: t("settings.default-browser-on") });
}

function searchRows() {
  const { searchEngine, searchAddress } = state.settings;
  const shown = view.asksSearch ? "own" : searchEngine;
  const choose = (name) => {
    const asksSearch = name === "own" && !searchAddress;
    change({ asksSearch });
    if (!asksSearch) setting("searchEngine", name);
  };
  const save = (event) => {
    event.preventDefault();
    setting("searchAddress", new FormData(event.target).get("address").trim());
    change({ asksSearch: false });
  };
  return [
    line("search-engine", t("settings.search"), list("search-engine", shown, ENGINES, choose), {
      symbol: "magnifying-glass",
      detail: t("settings.search-detail"),
    }),
    shown === "own" &&
      h(
        "form",
        { class: "option is-own-search", key: `own-search-${searchAddress}`, onsubmit: save },
        h(
          "div",
          { class: "option-text" },
          h("label", { for: "own-search" }, t("search-own.title")),
          h("p", {}, t("search-own.detail")),
        ),
        h("input", {
          id: "own-search",
          name: "address",
          type: "text",
          class: "input",
          initial: searchAddress,
          placeholder: "https://…/?q=%s",
          required: true,
          spellcheck: "false",
        }),
        h("button", { type: "submit", class: "button" }, t("save")),
      ),
  ];
}

const LANGUAGES = ["system", "french", "english"];

const languageRow = () =>
  line("language", t("settings.language"), choice("language", state.settings.language, LANGUAGES, (value) => setting("language", value)), {
    symbol: "globe",
    detail: t("settings.language-detail"),
  });

const styleRow = () =>
  line("style", t("settings.style"), choice("style", state.settings.style, ["simple", "cells"], (value) => reveal("style", value)), {
    symbol: "brush",
    detail: t("settings.style-detail"),
  });

/** What goes together, without a name: each line says enough. */
export const essentials = () =>
  h(
    "div",
    { class: "essentials", key: "essentials" },
    h("section", { class: "rows", key: "browser" }, defaultBrowserRow(), searchRows(), languageRow()),
    h("section", { class: "rows", key: "look" }, themeRow(), styleRow()),
    h("section", { class: "rows", key: "privacy" }, guardRow("block"), guardRow("forget")),
    h("section", { class: "rows", key: "tabs" }, !isLinux() && reopenRow(), folderRow(), comingRow()),
  );
