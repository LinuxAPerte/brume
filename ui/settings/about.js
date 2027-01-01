// The version of Brume, what it brings, and who made its parts.

import { change, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, t } from "../i18n.js";
import { button, icon } from "../parts.js";
import { updateRow } from "../updates.js";
import { group } from "./rows.js";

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
        // The first one is only for Windows.
        (isLinux() ? [2, 3, 4] : [1, 2, 3, 4]).map((index) => h("li", { key: index }, icon("done"), t(`news.${index}`))),
      ),
  ];
}

export function aboutPage() {
  const { version, engineVersion } = state.settings;
  return [
    news(),
    state.update && group("updates", updateRow()),
    group(
      "to-know",
      h(
        "div",
        { class: "about", key: "about" },
        h("p", {}, t("about.warning")),
        h("p", {}, t("about.version", { version, engine: engineVersion })),
        h("p", {}, t("about.licences")),
      ),
    ),
  ];
}
