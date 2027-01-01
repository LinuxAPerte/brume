// The lines that every page of the settings is made of, and the choices that several pages show.

import { send, setting, state } from "../bridge.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { button, icon, toggle } from "../parts.js";
import { openSection } from "../settings.js";

/** What only some people want to read about `title`. */
export const rest = (title, text) =>
  h("details", { class: "more" }, h("summary", { "aria-label": `${t("settings.more")}, ${title}` }, t("settings.more")), h("p", {}, text));

/** A name, one sentence, and the rest. `id` is the one of the control. */
export function words(id, title, control, { detail, more }) {
  // The name of a button is what is written on it.
  const isField = control?.tag === "input" || control?.props.class === "pick";
  return h(
    "div",
    { class: "option-text" },
    h(isField ? "label" : "span", { for: isField && id, id: `${id}-label` }, title),
    detail && h("p", { id: `${id}-detail` }, detail),
    more && rest(title, more),
  );
}

export function line(id, title, control, { symbol, class: extra = "", detail, more, ...props } = {}) {
  return h("div", { class: `option ${extra}`, key: id, ...props }, symbol && icon(symbol), words(id, title, control, { detail, more }), control);
}

/** The search and the other screens can lead to it. */
export const heading = (name) => h("h2", { id: `section-${name}`, tabindex: "-1", key: `${name}-title` }, t(`settings.${name}`));

/** Lines under one name. */
export const group = (name, ...lines) => [
  heading(name),
  h("section", { class: "rows", "aria-labelledby": `section-${name}`, key: name }, lines),
];

/** Side by side, for two or three short answers. */
export function choice(id, value, values, onchange) {
  return h(
    "div",
    { class: "choice", "data-choice": id, role: "radiogroup", "aria-labelledby": `${id}-label`, key: id },
    values.map((name) =>
      h(
        "label",
        { class: name === value ? "is-chosen" : "", "data-value": name, key: name },
        h("input", { type: "radio", name: id, checked: name === value, onchange: () => onchange(name) }),
        h("span", { class: "steady", "data-text": t(`${id}.${name}`) }, t(`${id}.${name}`)),
      ),
    ),
  );
}

/** A list that opens, for more answers. */
export function list(id, value, values, onchange) {
  return h(
    "span",
    { class: "pick" },
    // The answers have to be there before one of them can be shown: see `initial` in `dom.js`.
    h(
      "select",
      { id, "data-choice": id, "aria-describedby": `${id}-detail`, value, initial: value, onchange: (event) => onchange(event.target.value) },
      values.map((name) => h("option", { value: name, key: name }, t(`${id}.${name}`))),
    ),
    icon("caret-down"),
  );
}

export function switchRow(id, title, name, props = {}) {
  const control = toggle(id, state.settings[name], (value) => setting(name, value), { "aria-describedby": props.detail && `${id}-detail` });
  return line(id, title, control, props);
}

/** A line with something to do. */
export const actionRow = (id, title, label, onclick, props) =>
  line(id, title, button(label, onclick, { id, "aria-describedby": `${id}-label` }), props);

/** The way to a page that is not in the list of the parts. */
export const wayTo = (page, title, label, props) =>
  actionRow(`way-${page}`, title, [label, icon("caret-right")], () => openSection(page), props);

export const reopenRow = () =>
  switchRow("reopen-tabs", t("settings.reopen-tabs"), "reopenTabs", {
    symbol: "arrow-counter-clockwise",
    detail: t("settings.reopen-tabs-detail"),
    more: t("settings.reopen-tabs-more"),
  });

export const comingRow = () =>
  wayTo("moving", t("settings.coming"), t("settings.moving"), { symbol: "import", detail: t("settings.coming-detail") });

export function folderRow() {
  const parts = (state.settings.downloadFolder ?? "").split(/(?<=\\)/);
  return actionRow("folder", t("settings.folder"), t("settings.choose"), () => send("choose-download-folder"), {
    symbol: "folder",
    detail: h("span", { class: "path" }, parts.map((part) => h("span", {}, part))),
  });
}
