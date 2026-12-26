// Rows of the settings.

import { stroke } from "../art.js";
import { send, setting, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { button, icon, option, toggle } from "../parts.js";
import { siteList } from "../sites.js";

export function choice(id, value, values, onchange, icons = {}) {
  return h(
    "div",
    { class: "choice", "data-choice": id, role: "radiogroup", "aria-labelledby": `${id}-label`, key: id },
    values.map((name) =>
      h(
        "label",
        { class: name === value ? "is-chosen" : "", "data-value": name, key: name },
        h("input", { type: "radio", name: id, checked: name === value, onchange: () => onchange(name) }),
        icons[name] && icon(icons[name]),
        h("span", { class: "steady", "data-text": t(`${id}.${name}`) }, t(`${id}.${name}`)),
      ),
    ),
  );
}

/** `icons` has the one of each value, and the one of the row as `row`. */
export function choiceRow(id, title, detail, value, values, onchange, icons = {}) {
  return h(
    "div",
    { class: "option", key: id },
    icons.row && icon(icons.row),
    h("div", { class: "option-text" }, h("span", { id: `${id}-label` }, title), detail && h("p", {}, detail)),
    choice(id, value, values, onchange, icons),
  );
}

export function switchRow(id, title, detail, name, symbol) {
  const isOn = state.settings[name];
  return option(id, title, detail, toggle(id, isOn, (value) => setting(name, value)), symbol);
}

export const connection = () => [
  switchRow("https", t("settings.https"), t("settings.https-detail"), "httpsOnly", "encrypt"),
  switchRow("links", t("settings.links"), t("settings.links-detail"), "cleanLinks", "link"),
];

export function memoryRow() {
  const { memorySaver } = state.settings;
  return choiceRow(
    "memory",
    t("settings.memory-saver"),
    t(`memory.${memorySaver}-detail`),
    memorySaver,
    ["economical", "balanced", "off"],
    (value) => setting("memorySaver", value),
    { row: "moon" },
  );
}

export const forgottenRow = () =>
  choiceRow(
    "forgotten",
    t("settings.close-forgotten"),
    t("settings.close-forgotten-detail"),
    state.settings.closeForgotten,
    ["never", "day", "week", "month"],
    (value) => setting("closeForgotten", value),
    { row: "calendar" },
  );

export const memory = () => [memoryRow(), siteList("awake", state.settings.awakeSites)];

export function proxyForm() {
  const { proxyHost, proxyPort } = state.settings;
  return h(
    "form",
    {
      class: "option",
      key: `proxy-${proxyHost}-${proxyPort}-${view.refusals ?? 0}`,
      onsubmit: (event) => {
        event.preventDefault();
        const { host, port } = Object.fromEntries(new FormData(event.target));
        setting("proxy", { host: host.trim(), port: Number(port) });
      },
    },
    h(
      "div",
      { class: "option-text" },
      h("span", {}, t("mullvad.proxy")),
      h("p", {}, t("mullvad.proxy-detail")),
    ),
    h(
      "div",
      { class: "proxy-fields" },
      h("input", { class: "input", name: "host", "aria-label": t("mullvad.host"), initial: proxyHost, required: true, spellcheck: "false" }),
      h("input", { class: "input is-port", name: "port", type: "number", min: "1", max: "65535", "aria-label": t("mullvad.port"), initial: proxyPort, required: true }),
      h("button", { type: "submit", class: "button" }, t("save")),
    ),
  );
}

export function downloads() {
  return [
    h(
      "div",
      { class: "option", key: "folder" },
      h(
        "div",
        { class: "option-text" },
        h("span", {}, t("settings.folder")),
        h("p", { class: "path" }, (state.settings.downloadFolder ?? "").split(/(?<=\\)/).map((part) => h("span", {}, part))),
      ),
      button(t("settings.choose"), () => send("choose-download-folder")),
    ),
    switchRow("ask", t("settings.ask"), t("settings.ask-detail"), "askDownloadFolder"),
  ];
}

export function bookmarks() {
  return h(
    "div",
    { class: "option", key: "bookmarks" },
    h(
      "div",
      { class: "option-text" },
      h("span", {}, t("settings.bookmarks-file")),
      h("p", {}, t("settings.bookmarks-detail")),
    ),
    h(
      "div",
      { class: "button-pair" },
      button(t("settings.import"), () => send("import-bookmarks")),
      button(t("settings.export"), () => send("export-bookmarks"), {
        disabled: !state.bookmarks.length,
      }),
    ),
  );
}

export function about() {
  const { version, engineVersion } = state.settings;
  return h(
    "div",
    { class: "about", key: "about" },
    stroke("idle"),
    h(
      "div",
      {},
      h("p", {}, t("about.version", { version, engine: engineVersion })),
      h("p", {}, t("about.warning")),
      h("p", {}, t("about.licences")),
    ),
  );
}

