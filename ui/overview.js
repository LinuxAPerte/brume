// Every tab at once, by group, with a search.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { icon, iconButton, tabIcon } from "./parts.js";
import { closePanel, keepFocus, openPanel } from "./panels.js";
import { tabTitle } from "./tabs.js";
import { groupLabel } from "./column.js";
import { isSimple } from "./look.js";
import { tabPicture } from "./look-at.js";

const plain = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

function tile(tab) {
  const isActive = tab.id === state.tabs.active;
  const title = tabTitle(tab);
  const open = () => {
    closePanel();
    send("select-tab", { id: tab.id });
  };
  return h(
    "li",
    { class: `tile ${isActive ? "is-active" : ""}`, key: tab.id },
    h(
      "button",
      {
        type: "button",
        class: "tile-open",
        "aria-current": isActive ? "page" : null,
        onclick: open,
        onauxclick: (event) => event.button === 1 && send("close-tab", { id: tab.id }),
        oncontextmenu: (event) => {
          event.preventDefault();
          openPanel("tab-menu", { tab: tab.id, x: event.clientX, y: event.clientY });
        },
      },
      tabPicture(tab),
      h("span", { class: "tile-name" }, tabIcon(tab), h("span", { class: "tile-title" }, title)),
    ),
    iconButton("x", t("tab.close"), () => send("close-tab", { id: tab.id }), { class: "tile-close" }),
  );
}

export function overview() {
  const { text = "" } = view.panel;
  const words = plain(text).split(/\s+/).filter(Boolean);
  const isFound = (tab) => {
    const known = plain(`${tabTitle(tab)} ${tab.veiled ? "" : tab.url}`);
    return words.every((word) => known.includes(word));
  };
  const { list, groups } = state.tabs;
  const found = list.filter(isFound);
  const sections = [
    ...groups.map((group) => ({ key: group.id, name: groupLabel(group), tabs: found.filter((tab) => tab.group === group.id) })),
    { key: "pins", name: t("pin.list"), tabs: found.filter((tab) => tab.pin !== null) },
    {
      key: "others",
      name: groups.length > 0 && t("overview.others"),
      tabs: found.filter((tab) => tab.pin === null && tab.group === null),
    },
  ].filter(({ tabs }) => tabs.length);
  return h(
    "section",
    { class: "overview", role: "dialog", "aria-label": t("overview.title"), key: "overview", onkeydown: keepFocus(closePanel) },
    h(
      "header",
      {},
      h("h1", {}, t("overview.title")),
      h(
        "label",
        { class: "overview-search" },
        icon("magnifying-glass"),
        h("input", {
          type: "text",
          class: "field-text",
          spellcheck: "false",
          autocomplete: "off",
          placeholder: t("overview.search", { count: list.length }),
          "aria-label": t("overview.search", { count: list.length }),
          value: text,
          autofocus: true,
          oninput: (event) => change({ panel: { ...view.panel, text: event.target.value } }),
          onkeydown: (event) => {
            if (event.key !== "Enter" || !sections.length) return;
            closePanel();
            send("select-tab", { id: sections[0].tabs[0].id });
          },
        }),
      ),
      h("span", { class: "spacer" }),
      !isSimple() &&
        state.tabs.possible &&
        h(
          "button",
          { type: "button", class: "button", onclick: () => send("group", { action: "tidy" }) },
          icon("offer"),
          t("possible.make"),
        ),
      h(
        "button",
        {
          type: "button",
          class: "button is-primary",
          onclick: () => {
            closePanel();
            send("run", { action: "new-tab" });
          },
        },
        icon("plus"),
        t("tab.new"),
      ),
      iconButton("x", t("overview.close"), closePanel),
    ),
    h(
      "div",
      { class: "overview-groups" },
      sections.map(({ key, name, tabs }) =>
        h(
          "section",
          { key },
          name && h("h2", {}, name, h("span", { class: "group-count" }, t("group.count", { count: tabs.length }))),
          h("ul", {}, tabs.map(tile)),
        ),
      ),
      !found.length && h("p", { key: "nothing" }, t("overview.nothing")),
    ),
  );
}
