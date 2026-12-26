// What a tab looks like, next to a list where the user chooses one.

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { state, view } from "../bridge.js";
import { host, tabIcon } from "../parts.js";
import { tabTitle } from "../tabs.js";

export function tabPicture(tab) {
  const site = tab.kind === "page" && !tab.veiled ? host(tab.url).replace(/^www\./, "") : "";
  return h(
    "span",
    { class: "tile-page", "aria-hidden": "true" },
    tab.picture && !tab.veiled
      ? h("img", { src: `pictures/${tab.id}/${tab.picture}`, alt: "", loading: "lazy" })
      : [tabIcon(tab), h("span", {}, site)],
  );
}

export function lookAt(tab, place) {
  return h(
    "figure",
    { class: "look-at", key: "look" },
    tabPicture(tab),
    h(
      "figcaption",
      {},
      h("b", {}, tabTitle(tab)),
      tab.kind === "page" && !tab.veiled && h("span", {}, host(tab.url).replace(/^www\./, "")),
      place && h("span", {}, place),
      tab.sleep === "closed" && h("span", {}, t("tab.is-asleep")),
    ),
  );
}

/** The page of the tab under the mouse. Nothing can be pressed there. */
export function tabLook() {
  const { x, y } = view.panel;
  const tab = state.tabs.list.find((one) => one.id === view.panel.tab);
  if (!tab) return null;
  return h("div", { class: "tab-look", "aria-hidden": "true", key: "tab-look", vars: { "--x": `${x}px`, "--y": `${y}px` } }, lookAt(tab));
}
