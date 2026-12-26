// What the page of a closed view looked like, until the page itself is drawn again.

import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { button, host } from "./parts.js";

const giveWay = () => send("leave-picture");

function image(label, events) {
  const { tab, picture } = state.page;
  return h("img", {
    class: "page-picture",
    key: `picture-${picture}`,
    src: `/pictures/${tab}/${picture}`,
    alt: label,
    ...events,
  });
}

/** The page is on its way: the first press or move is for it. */
export function pagePicture() {
  const label = t("loading", { site: host(state.page.url) });
  return image(label, { onpointerdown: giveWay, onwheel: giveWay });
}

addEventListener("online", () => {
  if (state.page?.picture && state.page.problem?.kind === "load") send("run", { action: "reload" });
});

/** The page cannot come back now, for example without a network. */
export function lastPicture() {
  return h(
    "div",
    { class: "last-picture", key: "last-picture" },
    h(
      "div",
      { class: "last-picture-bar", role: "alert" },
      h("p", {}, t("picture.last", { site: host(state.page.url) })),
      button(t("action.reload"), () => send("run", { action: "reload" }), { class: "button is-primary" }),
    ),
    image(t("picture.alt")),
  );
}
