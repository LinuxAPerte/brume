// Small elements shared by all the screens.

import { change, state } from "./bridge.js";
import { h } from "./dom.js";
import { icon, smallIcon } from "./icons/index.js";
import { isSimple } from "./look.js";

export { icon, smallIcon };

/** Button made of an icon. `label` is read aloud and shown on hover. */
export function iconButton(name, label, onclick, props = {}) {
  const { class: extra = "", isSmall = false, ...rest } = props;
  return h(
    "button",
    { type: "button", title: label, "aria-label": label, onclick, ...rest, class: `icon-button ${extra}` },
    isSmall ? smallIcon(name) : icon(name),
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

/** A line with a text, a detail and the control it names. Only the simple style shows the icon. */
export function option(id, title, detail, control, symbol) {
  return h(
    "div",
    { class: "option", key: id },
    isSimple() && symbol && icon(symbol),
    h(
      "div",
      { class: "option-text" },
      h("label", { for: id }, title),
      detail && h("p", { id: `${id}-detail` }, detail),
    ),
    control,
  );
}

/** Icon of a site, or the first letter of its name. */
export function siteIcon(source, name) {
  if (source) return h("img", { class: "site-icon", src: source, alt: "", key: source });
  const letter = (name ?? "").replace(/^www\./, "").trim().charAt(0).toUpperCase();
  return letter
    ? h("span", { class: "site-icon letter", "aria-hidden": "true", key: "letter" }, letter)
    : icon("globe");
}

export function tabIcon(tab) {
  if (tab.veiled) return icon("eye-slash");
  if (tab.kind === "settings") return icon(isSimple() ? "color-gear" : "gear");
  if (tab.kind === "new-tab") {
    return isSimple() ? h("img", { class: "site-icon", src: "art/logo.png", alt: "", key: "logo" }) : icon("mist");
  }
  if (tab.loading) return h("span", { class: "wait", key: "wait" });
  if (tab.problem) return icon("warning");
  if (tab.bubble) return icon("bubble");
  return siteIcon(tab.icon && `icons/tabs/${tab.id}/${tab.icon}`, host(tab.url));
}

export function bookmarkIcon(bookmark) {
  return siteIcon(bookmark.icon && `icons/bookmarks/${bookmark.icon}`, bookmark.title);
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
