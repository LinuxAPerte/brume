// Command palette: tabs, bookmarks and actions.

import { change, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { isToday, sinceThen, t } from "./i18n.js";
import { backdrop, closePanel, keepFocus } from "./panels.js";
import { icon } from "./parts.js";
import { moveInResults, resultList, showCurrent } from "./results.js";
import { groupName } from "./column.js";
import { isSimple } from "./look.js";
import { lookAt } from "./look-at.js";
import * as suggest from "./suggest.js";

const LIST = "palette-results";

/** The part of a title that the user typed stands out. */
function marked(title, text) {
  const word = suggest.plain(text).split(/\s+/).find(Boolean);
  const known = suggest.plain(title);
  const start = word && known.length === title.length ? known.indexOf(word) : -1;
  if (start < 0) return title;
  const end = start + word.length;
  return [title.slice(0, start), h("mark", {}, title.slice(start, end)), title.slice(end)];
}

/** Where the tab is. */
function tabPlace({ pin, group, sleep }) {
  const known = state.tabs.groups.find((one) => one.id === group);
  return [pin !== null && t("tab.is-pinned"), known && groupName(known), sleep === "closed" && t("tab.is-asleep")]
    .filter(Boolean)
    .join(", ");
}

const closedTitle = () =>
  t(state.tabs.closedToday.every((tab) => isToday(tab.closed)) ? "palette.closed-today" : "palette.closed-lately");

function groups(text) {
  const isEmpty = !text.trim();
  const placed = (items) =>
    items.map(({ detail, tab, ...item }) => ({
      ...item,
      tab,
      hint: null,
      marked: marked(item.title, text),
      place: (tab && tabPlace(tab)) || detail,
    }));
  const typed = !isEmpty && { ...suggest.typed(text, {}), title: t("palette.look-up", { text: text.trim() }), detail: null, icon: icon("magnifying-glass") };
  return [
    { title: t("palette.open-tabs"), items: placed(suggest.tabs(text, isEmpty ? 5 : 6)) },
    { title: t("palette.groups"), items: placed(suggest.tabGroups(text, 5)) },
    { title: closedTitle(), items: placed(suggest.closedTabs(text, isEmpty ? 4 : 5)) },
    { title: t("palette.bookmarks"), items: isEmpty ? [] : placed(suggest.bookmarks(text, 6)) },
    { title: t("palette.actions"), items: suggest.actions(text, isEmpty ? 20 : 6) },
    { title: t("palette.web"), items: typed ? [typed] : [] },
  ];
}

export function palette() {
  const { text = "", current = 0 } = view.panel;
  const shown = groups(text);
  const items = shown.flatMap((group) => group.items);
  const choose = (index) => {
    change({ panel: { ...view.panel, current: index } });
    queueMicrotask(() => showCurrent(LIST));
  };
  const run = (index, event) => {
    closePanel();
    items[index].run(event);
  };
  return [
    backdrop(closePanel, { isDim: true }),
    h(
      "section",
      {
        class: "palette",
        role: "dialog",
        "aria-label": t("palette.title"),
        key: "palette",
        onkeydown: keepFocus(closePanel),
      },
      h(
        "div",
        { class: "palette-field" },
        icon("magnifying-glass"),
        h("input", {
          class: "field-text",
          type: "text",
          spellcheck: "false",
          autocomplete: "off",
          role: "combobox",
          "aria-label": t("palette.title"),
          "aria-expanded": true,
          "aria-controls": LIST,
          "aria-activedescendant": items.length ? `${LIST}-${current}` : null,
          placeholder: t("palette.placeholder"),
          value: text,
          autofocus: true,
          oninput: (event) =>
            change({ panel: { ...view.panel, text: event.target.value, current: 0 } }),
          onkeydown: (event) => moveInResults(event, items.length, current, choose, run),
        }),
      ),
      h(
        "div",
        { class: "palette-body" },
        resultList(LIST, t("palette.title"), shown, current, run),
        items[current]?.tab && lookAt(items[current].tab, !isSimple() && t("tab.opened", { when: sinceThen(items[current].tab.opened) })),
      ),
    ),
  ];
}
