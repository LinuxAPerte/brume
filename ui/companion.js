// The stroke at the bottom of the tabs: it shows what the browser is doing.

import { stroke, wake } from "./art.js";
import { refresh, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { problemMood } from "./problem.js";

/** Milliseconds before it stops moving when nothing happens. */
const REST = 15_000;

export function mood() {
  const { page, downloads } = state;
  if (page?.sealed.length > 0 || downloads.some((item) => item.state === "dangerous")) return "danger";
  if (state.question) return "waiting";
  if (page?.problem) {
    const shown = problemMood();
    // The search is over.
    return shown === "searching" ? "error" : shown;
  }
  const isLooking = view.typed || view.panel?.name === "palette" || view.find;
  if (isLooking || state.import.step.name === "reading") return "searching";
  if (page?.kind === "page" && page.loading) return "loading";
  if (downloads.some((item) => item.state === "running")) return "downloading";
  // The page was stopped before it appeared.
  if (page?.kind === "page" && !page.painted) return "asleep";
  return "idle";
}

let shown = { mood: null, isStill: false };
let rest = null;

export function companion() {
  const current = mood();
  if (current !== shown.mood) {
    shown = { mood: current, isStill: false };
    wake();
    clearTimeout(rest);
    rest = setTimeout(() => {
      shown.isStill = true;
      refresh();
    }, REST);
  }
  return h(
    "div",
    { class: `companion is-${current}`, "data-drag": "", key: "companion" },
    stroke(current, { isSmall: true, isStill: shown.isStill }),
    h("span", {}, t(`mood.${current}`)),
  );
}
