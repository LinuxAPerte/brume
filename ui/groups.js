// What opens for a group of tabs: its list, its name and its colour.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { iconButton } from "./parts.js";
import { item } from "./menus.js";
import { backdrop, closePanel, keepFocus, openPanel } from "./panels.js";
import { tabRow } from "./tabs.js";
import { closeSoon, groupLabel, inGroup, stayOpen } from "./column.js";
import { lookAt } from "./look-at.js";

const COLOURS = ["green", "blue", "violet", "orange", "red", "yellow", "pink", "grey"];

const wanted = () => state.tabs.groups.find((group) => group.id === view.panel.group);
const act = (action, data) => () => {
  closePanel();
  send("group", { action, ...data });
};

function card(name, label, props, ...content) {
  const { x, y, isLookedAt } = view.panel;
  return [
    // The click that comes on the card gives it the keyboard.
    !isLookedAt && backdrop(closePanel),
    h(
      "section",
      {
        class: `group-card ${name}`,
        role: "dialog",
        "aria-label": label,
        tabindex: "-1",
        autofocus: !isLookedAt,
        onpointerdown: () => isLookedAt && change({ panel: { ...view.panel, isLookedAt: false } }),
        key: name,
        vars: { "--x": `${x}px`, "--y": `${y}px` },
        onkeydown: keepFocus(closePanel),
        ...props,
      },
      content,
    ),
  ];
}

export function groupList() {
  const group = wanted();
  if (!group) return null;
  const tabs = inGroup(group.id);
  const { x, y, look } = view.panel;
  const shown = tabs.find((tab) => tab.id === look) ?? tabs.find((tab) => tab.id === state.tabs.active) ?? tabs[0];
  const lookFrom = (event) => {
    const id = Number(event.target.closest("[data-tab]")?.dataset.tab);
    if (id && id !== view.panel.look) change({ panel: { ...view.panel, look: id } });
  };
  return card(
    "is-list",
    group.name,
    { onpointerenter: stayOpen, onpointerleave: closeSoon },
    h(
      "header",
      {},
      groupLabel(group),
      h("span", { class: "group-count" }, t("group.count", { count: tabs.length })),
      iconButton("plus", t("group.add"), act("add", { id: group.id })),
      iconButton("dots-three", t("group.edit"), () => openPanel("group-edit", { group: group.id, x, y })),
    ),
    h(
      "div",
      { class: "group-body" },
      h(
        "div",
        { class: "tabs", role: "tablist", "aria-label": group.name, onpointerover: lookFrom, onfocusin: lookFrom },
        tabs.map(tabRow),
      ),
      shown && lookAt(shown),
    ),
  );
}

/** Names a new group for a tab. What changes in one that is there shows at once. */
export function groupEdit() {
  const { tab, colour: chosen } = view.panel;
  const group = tab ? null : wanted();
  if (!group && !tab) return null;
  const isFree = (_, index) => !state.tabs.groups.some((known) => known.colour === index);
  const present = group?.colour ?? chosen ?? Math.max(0, COLOURS.findIndex(isFree));
  const wish = ({ name, colour }) => ({ name: name.value, colour: Number(colour.value) });
  const oninput = ({ currentTarget: { elements } }) => {
    if (group) send("group", { action: "edit", id: group.id, ...wish(elements) });
    else change({ panel: { ...view.panel, colour: wish(elements).colour } });
  };
  const onsubmit = (event) => {
    event.preventDefault();
    const { elements } = event.currentTarget;
    closePanel();
    if (!group) send("group", { action: "new", tab, ...wish(elements) });
  };
  const line = (name, symbol, action, data) =>
    item({ label: t(name), icon: symbol, run: () => send("group", { action, id: group.id, ...data }) }, closePanel);
  return card(
    "is-edit",
    t(group ? "group.edit" : "group.new"),
    {},
    h(
      "form",
      { oninput, onsubmit },
      h("input", {
        type: "text",
        name: "name",
        class: "input",
        maxlength: "40",
        placeholder: t("group.name"),
        "aria-label": t("group.name"),
        initial: group?.name ?? "",
        autofocus: true,
      }),
      h(
        "div",
        { class: "group-colours", role: "radiogroup", "aria-label": t("group.colour") },
        COLOURS.map((colour, index) =>
          h("input", {
            type: "radio",
            name: "colour",
            value: String(index),
            checked: index === present,
            "data-colour": index,
            title: t(`colour.${colour}`),
            "aria-label": t(`colour.${colour}`),
            key: colour,
          }),
        ),
      ),
      h("button", { type: "submit", class: "button is-primary" }, t(group ? "group.done" : "group.create")),
    ),
    group && [
      h("hr", {}),
      line("group.add", "plus", "add"),
      line(group.isFolded ? "group.unfold" : "group.fold", group.isFolded ? "caret-down" : "caret-up", "fold", { folded: !group.isFolded }),
      line("group.undo", "group", "undo"),
      line("group.close", "x", "close"),
    ],
  );
}
