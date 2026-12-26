// The bubble: a page whose wire to the network is cut before the user gives it anything.

import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { button, icon } from "./parts.js";

/** The wire from the page to the network, in one piece or in two. */
function wire(isCut) {
  return h(
    "span",
    { class: `wire ${isCut ? "is-cut" : ""}`, "aria-hidden": "true" },
    h("span", { class: "wire-half" }),
    icon(isCut ? "scissors" : "plug"),
    h("span", { class: "wire-half" }),
  );
}

/** A page can try the same host again and again. */
function refusedHosts(refused) {
  const total = refused.reduce((sum, [, count]) => sum + count, 0);
  const names = refused.slice(0, 3).map(([host]) => host);
  if (refused.length > names.length) names.push("…");
  return t("bubble.refused", { count: total, hosts: names.join(", ") });
}

export function bubbleBar() {
  const bubble = state.page?.bubble;
  if (!bubble) return null;
  const { cut, refused } = bubble;
  return h(
    "div",
    { class: `bubble-bar ${cut ? "is-cut" : ""}`, role: "status", key: "bubble" },
    icon("bubble"),
    h(
      "span",
      { class: "bubble-text" },
      h("strong", {}, t(cut ? "bubble.cut" : "bubble.open")),
      h("span", {}, cut && refused.length ? refusedHosts(refused) : t(cut ? "bubble.cut-detail" : "bubble.open-detail")),
    ),
    wire(cut),
    !cut && button(t("bubble.cut-now"), () => send("run", { action: "cut-wire" }), { class: "button is-small" }),
  );
}
