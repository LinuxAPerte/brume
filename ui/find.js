// Search in the page. The bar takes its own space, so that it hides nothing.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { iconButton } from "./parts.js";
import { usedField } from "./writing.js";

/** `view.find` holds `{ term, matchCase }` while the bar is open. */
export function openFind() {
  change({ find: view.find ?? { term: "", matchCase: false } });
  queueMicrotask(() => {
    const field = document.getElementById("find-field");
    field?.focus();
    field?.select();
  });
}

/** `isLost` when its page went away: the user has not finished, and the keyboard stays here. */
export function closeFind(isLost = false) {
  if (!view.find) return;
  const keepsKeyboard = isLost && usedField()?.id === "find-field";
  change({ find: null });
  send("find-stop", { keepsKeyboard });
}

function search(changes) {
  const find = { ...view.find, ...changes };
  change({ find });
  send("find", find);
}

function result(term, found) {
  if (!term || !found) return "";
  const [current, count] = found;
  return count ? t("find.position", { current: Math.max(current, 1), count }) : t("find.none");
}

export function findBar() {
  const { term, matchCase } = view.find;
  const { found } = state.page;
  const isMissing = Boolean(term && found && !found[1]);
  const next = (backwards) => () => send("find-next", { backwards });
  return h(
    "div",
    {
      class: "find-bar",
      role: "search",
      key: "find",
      onkeydown: (event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        closeFind();
      },
    },
    h("input", {
      id: "find-field",
      class: `input ${isMissing ? "is-missing" : ""}`,
      type: "text",
      spellcheck: "false",
      "aria-label": t("find.title"),
      placeholder: t("find.title"),
      value: term,
      oninput: (event) => search({ term: event.target.value }),
      onkeydown: (event) => {
        if (event.key === "Enter" && term) next(event.shiftKey)();
      },
    }),
    h("span", { class: "find-result", role: "status" }, result(term, found)),
    iconButton("caret-up", t("find.previous"), next(true), { disabled: !found?.[1] }),
    iconButton("caret-down", t("find.next"), next(false), { disabled: !found?.[1] }),
    h(
      "label",
      { class: "check" },
      h("input", {
        type: "checkbox",
        checked: matchCase,
        onchange: (event) => search({ matchCase: event.target.checked }),
      }),
      t("find.match-case"),
    ),
    h("span", { class: "spacer" }),
    iconButton("x", t("find.close"), () => closeFind()),
  );
}
