// Small elements shared by all the screens.

import { change, state } from "./bridge.js";
import { h } from "./dom.js";
import { icon } from "./icons/index.js";
import { isSimple } from "./look.js";

export { icon };

/** Button made of an icon. `label` is read aloud and shown on hover. */
export function iconButton(name, label, onclick, props = {}) {
  const { class: extra = "", isSmall = false, ...rest } = props;
  return h(
    "button",
    { type: "button", title: label, "aria-label": label, onclick, ...rest, class: `icon-button ${extra}` },
    icon(name, isSmall ? "is-small" : ""),
  );
}

export function button(label, onclick, props = {}) {
  return h("button", { type: "button", class: "button", onclick, ...props }, label);
}

/** Blocks that fill up. `done` goes from 0 to 1, or is `null` when nobody knows. */
export function progress(label, done, props = {}) {
  return h("div", {
    class: `progress ${done === null ? "is-unknown" : ""}`,
    role: "progressbar",
    "aria-label": label,
    "aria-valuemin": "0",
    "aria-valuemax": "100",
    "aria-valuenow": done === null ? null : String(Math.round(done * 100)),
    vars: { "--progress": String(done ?? 0) },
    ...props,
  });
}

/** On or off. `describedby` names the element that explains it. */
export function toggle(id, isOn, onchange, props = {}) {
  return h("input", {
    type: "checkbox",
    role: "switch",
    class: "switch",
    id,
    checked: isOn,
    onchange: (event) => onchange(event.target.checked),
    ...props,
  });
}

/** A line with a text, a detail and the control it names. */
export function option(id, title, detail, control, symbol) {
  return h(
    "div",
    { class: "option", key: id },
    symbol && icon(symbol),
    h(
      "div",
      { class: "option-text" },
      h("label", { for: id }, title),
      detail && h("p", { id: `${id}-detail` }, detail),
    ),
    control,
  );
}

/** Icons that could not be drawn in cells. */
const lost = new Set();

/** Icon of a site, or the first letter of its name. `cells` is how many it has on each side, in this style. */
export function siteIcon(source, name, cells = 12) {
  const inCells = !isSimple() && state.settings.siteIcons === "cells";
  if (source && !(inCells && lost.has(source))) {
    const onerror = () => {
      lost.add(source);
      change({});
    };
    return inCells
      ? h("img", { class: "site-icon in-cells", src: `${source}?cells=${cells}`, alt: "", key: `${source}-${cells}`, onerror })
      : h("img", { class: "site-icon", src: source, alt: "", key: source });
  }
  const letter = (name ?? "").replace(/^www\./, "").trim().charAt(0).toUpperCase();
  return letter
    ? h("span", { class: "site-icon letter", "aria-hidden": "true", key: "letter" }, letter)
    : icon("globe");
}

export function tabIcon(tab, cells) {
  if (tab.veiled) return icon("eye-slash");
  if (tab.kind === "settings") return icon("color-gear");
  if (tab.kind === "new-tab") return h("img", { class: "site-icon", src: "art/logo.png", alt: "", key: "logo" });
  if (tab.loading) return h("span", { class: "wait", key: "wait" });
  if (tab.problem) return icon("warning");
  if (tab.bubble) return icon("bubble");
  return siteIcon(tab.icon && `icons/tabs/${tab.id}/${tab.icon}`, host(tab.url), cells);
}

export function bookmarkIcon(bookmark, cells) {
  return siteIcon(bookmark.icon && `icons/bookmarks/${bookmark.icon}`, bookmark.title, cells);
}

export function host(address) {
  return URL.parse(address)?.host ?? "";
}

/** Address without what everyone expects: the encrypted protocol and an empty path. */
export function shortAddress(address) {
  return address.replace(/^https:\/\//, "").replace(/^([^/?#]+)\/$/, "$1");
}

/** Bookmarks grouped by folder. Those without a folder come first. */
export function folders() {
  const groups = new Map([["", []]]);
  for (const bookmark of state.bookmarks) {
    if (!groups.has(bookmark.folder)) groups.set(bookmark.folder, []);
    groups.get(bookmark.folder).push(bookmark);
  }
  return groups;
}

export function copy(text) {
  navigator.clipboard.writeText(text).then(
    () => change({ toast: { code: "copied" } }),
    () => change({ toast: { code: "copy-failed" } }),
  );
}
