// Turns the drawn icons into shapes.

import { h } from "../dom.js";
import { isSimple } from "../look.js";
import { ACTIONS } from "./actions.js";
import { SMALL } from "./small.js";
import { THINGS } from "./things.js";

const LARGE = { ...ACTIONS, ...THINGS };
const shapes = new Map();

/** One rectangle for each run of the same cell. */
function outline(drawing, cell) {
  const runs = new RegExp(`\\${cell}+`, "g");
  return drawing
    .trim()
    .split("\n")
    .flatMap((row, y) =>
      [...row.matchAll(runs)].map(({ 0: { length }, index }) => `M${index} ${y}h${length}v1h-${length}z`),
    )
    .join("");
}

function shape(name, isSmall) {
  const key = `${name} ${isSmall}`;
  if (!shapes.has(key)) {
    const drawing = (isSmall ? SMALL : LARGE)[name];
    shapes.set(key, { full: outline(drawing, "#"), soft: outline(drawing, "+") });
  }
  return shapes.get(key);
}

function drawn(name, isSmall) {
  const { full, soft } = shape(name, isSmall);
  const size = isSmall ? 8 : 12;
  return h(
    "svg",
    {
      class: `icon ${isSmall ? "is-small" : ""}`,
      viewBox: `0 0 ${size} ${size}`,
      "aria-hidden": "true",
      key: `icon-${name}`,
    },
    soft && h("path", { class: "is-soft", d: soft }),
    h("path", { d: full }),
  );
}

/** An icon of the simple style: see `symbols` in `build/interface.rs`. */
export function symbol(name, extra = "") {
  return h("svg", { class: `icon ${extra}`, "aria-hidden": "true", key: `symbol-${name}` }, h("use", { href: `#icon-${name}` }));
}

export const icon = (name) => (isSimple() ? symbol(name) : drawn(name, false));

export const smallIcon = (name) => (isSimple() ? symbol(name, "is-small") : drawn(name, true));
