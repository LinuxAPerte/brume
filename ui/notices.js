// Short messages. Above a page they take their own line, because the interface is under it.

import { change, send, showsPage, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { t } from "./i18n.js";
import { button, host, icon, iconButton } from "./parts.js";

const DURATION = 7000;

let timer = null;

export function showToast({ code, count, tab }) {
  // The button of the toolbar already shows it.
  if (code === "download-started") return;
  change({ toast: { code, count, tab } });
}

function close() {
  change({ toast: null });
}

/** Restarts the clock when the message changes. */
export function watchToast() {
  if (view.toast === watchToast.last) return;
  watchToast.last = view.toast;
  clearTimeout(timer);
  if (view.toast) timer = setTimeout(close, DURATION);
}

/** The other messages tell what did not work. */
const GOOD_NEWS = [
  "bookmarks-exported",
  "bookmarks-imported",
  "copied",
  "csv-erased",
  "download-started",
  "fill-name-only",
  "import-undone",
  "login-kept",
  "already-open",
];

export function toast() {
  if (!view.toast) return null;
  return h(
    "div",
    { class: `toast ${showsPage() ? "is-docked" : ""}`, role: "status", key: "toast" },
    icon(GOOD_NEWS.includes(view.toast.code) ? "check" : "warning"),
    h("span", {}, t(`toast.${view.toast.code}`, { count: view.toast.count })),
    view.toast.tab &&
      button(t("toast.go"), () => {
        send("select-tab", { id: view.toast.tab });
        close();
      }, { class: "button is-small" }),
    iconButton("x", t("close"), close),
  );
}

/** The page tried to send what the user is typing to another site. */
export function sealedNotice() {
  const [sealed, ...others] = state.page?.sealed ?? [];
  if (!sealed) return null;
  const count = [
    t("sealed.count", { count: sealed.count }),
    others.length > 0 && t("sealed.others", { count: others.length }),
  ];
  return h(
    "div",
    { class: "docked-notice", role: "status", key: `sealed-${sealed.host}` },
    icon("lock-simple"),
    h("span", {}, t(`sealed.${sealed.kind}`, { site: sealed.host }), " ", h("span", { class: "answer" }, count.filter(Boolean).join(" "))),
    givingButton(t("sealed.allow"), `${sealed.kind} ${sealed.host}`, () => send("answer-sealed", { allow: sealed.host, kind: sealed.kind }), {
      class: "button is-small",
    }),
    iconButton("x", t("close"), () => send("answer-sealed", { allow: null })),
  );
}

/** A page tried to open a window by itself. */
export function blockedWindow() {
  const address = state.page?.blockedWindow;
  if (!address) return null;
  const answer = (open) => () => send("open-blocked-window", { open, address });
  return h(
    "div",
    { class: "docked-notice", role: "status", key: "blocked-window" },
    icon("prohibit"),
    // An address without a site is a text that the page chose.
    h("span", {}, t("popup.blocked", { site: host(address) || t("popup.no-site") })),
    // Brume does not open the others: the engine never lets a page open a file.
    /^https?:/.test(address) && givingButton(t("popup.open"), address, answer(true), { class: "button is-small" }),
    iconButton("x", t("close"), answer(false)),
  );
}
