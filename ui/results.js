// A text field with a list of results driven by the arrow keys.

import { h } from "./dom.js";
import { icon } from "./icons/index.js";

/**
 * Keys that move in the list. Returns `true` when the key was used.
 * `choose(index)` changes the current result, `run(index, event)` runs it.
 */
export function moveInResults(event, count, current, choose, run) {
  const moves = { ArrowDown: 1, ArrowUp: -1 };
  if (event.key in moves && count) {
    event.preventDefault();
    choose((current + moves[event.key] + count) % count);
    return true;
  }
  if (event.key === "Enter" && !event.isComposing && count) {
    event.preventDefault();
    run(current, event);
    return true;
  }
  return false;
}

/** `list` names the element for the field that controls it. */
export function resultList(list, label, groups, current, run) {
  let index = -1;
  return h(
    "div",
    { class: "results", id: list, role: "listbox", "aria-label": label },
    groups.map(({ title, items }) =>
      items.length === 0
        ? null
        : h(
            "div",
            { class: "result-group", role: "group", "aria-label": title, key: title ?? "first" },
            title && h("div", { class: "result-title", "aria-hidden": "true" }, title),
            items.map((item) => {
              index += 1;
              return row(list, item, index, index === current, run);
            }),
          ),
    ),
  );
}

function row(list, item, index, isCurrent, run) {
  return h(
    "div",
    {
      class: "result",
      id: `${list}-${index}`,
      role: "option",
      "aria-selected": isCurrent,
      key: item.key,
      // The field keeps the keyboard.
      onpointerdown: (event) => event.preventDefault(),
      onclick: (event) => run(index, event),
    },
    item.icon,
    h("span", { class: "result-text" }, item.marked ?? item.title),
    item.place && h("span", { class: "result-place" }, item.place),
    item.detail && h("span", { class: "result-detail" }, item.detail),
    item.hint && h("span", { class: "result-hint" }, item.hint),
    isCurrent && icon("enter", "is-cue"),
  );
}

/** Keeps the current result in sight. */
export function showCurrent(list) {
  document.querySelector(`#${list} [aria-selected="true"]`)?.scrollIntoView({ block: "nearest" });
}
