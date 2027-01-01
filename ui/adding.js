// The card that adds an extension: what it could do, in simple words, then the question.

import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { isSimple } from "./look.js";
import { closePanel, popover } from "./panels.js";
import { button, icon, progress } from "./parts.js";

/** Those that touch what the user types or their accounts are told apart. */
const RIGHTS = {
  "all-pages": { symbol: "warning", isStrong: true },
  cookies: { symbol: "cookie", isStrong: true },
  requests: { symbol: "eye", isStrong: true },
  history: { symbol: "clock", isStrong: true },
  tabs: { symbol: "tabs", isStrong: true },
  "read-clipboard": { symbol: "clipboard", isStrong: true, isAlone: true },
  location: { symbol: "map-pin", isStrong: true, isAlone: true },
  "some-pages": { symbol: "globe", isStrong: true },
  blocking: { symbol: "shield-check" },
  "write-clipboard": { symbol: "clipboard", isAlone: true },
  notifications: { symbol: "bell", isAlone: true },
};
/** Sites that are named before the others are counted. */
const NAMED = 3;

function sitesOf({ sites }) {
  const names = [...new Set(sites.map((site) => (site === "file://" ? t("extensions.local-files") : site.replace(/^\*\./, ""))))];
  const named = names.slice(0, NAMED).join(", ");
  const count = names.length - NAMED;
  return count > 0 ? t("extensions.more-sites", { sites: named, count }) : named;
}

function line(name, symbol, isStrong, detail) {
  return h(
    "li",
    { key: name, class: isStrong ? "is-strong" : "" },
    isSimple() ? h("i", { class: "badge" }, icon(symbol)) : icon(symbol),
    h("span", {}, h("b", {}, t(`extensions.${name}`)), detail && h("small", {}, detail)),
  );
}

/** What an extension can do, the strongest first. */
export function rightsList({ rights, limits }) {
  return h(
    "ul",
    { class: "extension-rights", key: "rights" },
    rights.list.map((name) => {
      const { symbol, isStrong, isAlone } = RIGHTS[name];
      return line(name, symbol, isStrong, isAlone ? null : t(`extensions.${name}-detail`, { sites: sitesOf(rights) }));
    }),
    line("own", "gear", false, t("extensions.own-detail")),
    limits.map((name) => h("li", { key: name }, icon("info"), h("span", {}, h("small", {}, t(`extensions.${name}`))))),
  );
}

export const extensionIcon = ({ icon: name }) =>
  name ? h("img", { class: "extension-icon", src: `extensions/${name}`, alt: "", key: name }) : icon("puzzle-piece");

export const storeOf = ({ source }) => t(`extensions.store-${source?.store ?? "file"}`);

const actions = (...buttons) => h("div", { class: "form-actions", key: "actions" }, buttons);

function asking(extension) {
  const { name, author, version } = extension;
  const isSigned = Boolean(extension.source.store);
  return [
    extensionIcon(extension),
    h("h2", { key: "title" }, t(extension.isUpdate ? "extensions.ask-update" : "extensions.ask", { name })),
    h(
      "p",
      { class: "extension-origin", key: "origin" },
      [author, storeOf(extension), t("extensions.version", { version })].filter(Boolean).join(", "),
    ),
    rightsList(extension),
    h(
      "p",
      { class: `extension-proof ${isSigned ? "" : "is-warning"}`, key: "proof" },
      icon(isSigned ? "done" : "warning"),
      h("span", {}, t(isSigned ? "extensions.signed" : "extensions.not-verified")),
    ),
    actions(
      button(t("cancel"), closePanel, { key: "cancel" }),
      button(t(extension.isUpdate ? "extensions.update" : "extensions.accept"), () => send("accept-extension"), {
        class: "button is-primary",
        id: "accept-extension",
        key: "accept",
      }),
    ),
  ];
}

function waiting(step) {
  const text = t(`extensions.${step}`);
  return [
    icon("puzzle-piece"),
    h("p", { role: "status", key: "text" }, text),
    progress(text, null, { key: "progress" }),
    step === "fetching" && actions(button(t("cancel"), closePanel, { key: "cancel" })),
  ];
}

function refused({ code, about, search }) {
  const look = () => {
    closePanel();
    send("navigate", { input: search, newTab: true, background: false });
  };
  return [
    icon("warning"),
    h("h2", { key: "title" }, t("extensions.refused")),
    h("p", { role: "status", key: "why" }, t(`extensions.why-${code}`, { about })),
    actions(
      button(t("close"), closePanel, { key: "close" }),
      search && button(t("extensions.search-elsewhere"), look, { class: "button is-primary", key: "search" }),
    ),
  ];
}

export function addingCard() {
  const { adding } = state.extension;
  if (!adding) return null;
  const { step } = adding;
  const content = step === "asking" ? asking(adding) : step === "refused" ? refused(adding.why) : waiting(step);
  return popover({ label: t("extensions.add"), class: `is-centred extension-card is-${step}` }, content);
}

/** In the address, on the page of an extension in a store. */
export const addButton = () =>
  button([icon("puzzle-piece"), t("extensions.add")], () => send("add-extension", { link: null }), {
    class: "add-extension-button",
    id: "add-extension-button",
    key: "add-extension",
  });
