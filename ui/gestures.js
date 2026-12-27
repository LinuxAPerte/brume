// Small movements that answer what has just happened.

import { mayMove } from "./art.js";
import { state } from "./bridge.js";

const TIMING = { duration: 220, easing: "cubic-bezier(0.2, 0.8, 0.3, 1)" };
const POP = { scale: [1, 1.4, 1] };
const GROW = { scale: [1, 1.12, 1] };
const TURN = { rotate: ["-180deg", "0deg"] };
const FALL = { translate: ["0 -7px", "0 0"], opacity: [0, 1] };

const count = (wanted) => state.downloads.filter((item) => item.state === wanted).length;
let former = null;

/** What the movements depend on. */
function facts() {
  const { page, tabs } = state;
  const sizes = Map.groupBy(tabs.list, (tab) => tab.group);
  return {
    // The page of a tab arrives after the tab.
    place: `${tabs.active} ${page?.url}`,
    isLoading: Boolean(page?.loading),
    isBookmarked: Boolean(page?.bookmark),
    running: count("running"),
    done: count("done"),
    groups: new Map(tabs.groups.map(({ id, isFolded }) => [id, { isFolded, size: sizes.get(id)?.length ?? 0 }])),
  };
}

/** Called once the interface is drawn. */
export function answer() {
  const [before, now] = [former, facts()];
  former = now;
  if (!before || !mayMove()) return;
  const move = (where, frames) => document.querySelector(where)?.animate(frames, TIMING);
  // Another page has another state, and nothing has happened to it.
  if (before.place === now.place) {
    if (now.isBookmarked && !before.isBookmarked) move("#bookmark-button .icon", POP);
    if (before.isLoading && !now.isLoading) move("#reload-button .icon", TURN);
  }
  if (now.running > before.running) move("#downloads-button .icon", FALL);
  else if (now.done > before.done) move("#downloads-button .icon", POP);
  for (const [id, { isFolded, size }] of now.groups) {
    const known = before.groups.get(id);
    if (!known) continue;
    const head = `.frame [data-group="${id}"] .group-head`;
    if (size > known.size) move(`${head} .group-label`, GROW);
    if (isFolded !== known.isFolded) move(`${head} > .icon:last-child`, { rotate: [isFolded ? "90deg" : "-90deg", "0deg"] });
  }
}
