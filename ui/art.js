// The strokes of mist and the hills. Each stroke is an animated image next to a still one.

import { refresh, state } from "./bridge.js";
import { h } from "./dom.js";
import { isSimple } from "./look.js";
import { icon } from "./parts.js";

const reduced = matchMedia("(prefers-reduced-motion: reduce)");
reduced.addEventListener("change", refresh);

/** Milliseconds without a gesture before the drawings stop: a window that nobody touches must cost nothing. */
const REST = 15_000;
let isResting = false;
let rest = null;

/** The user made a gesture, or something else is shown. */
export function wake() {
  clearTimeout(rest);
  rest = setTimeout(() => {
    isResting = true;
    refresh();
  }, REST);
  if (isResting) refresh();
  isResting = false;
}

let place = "";
window.addEventListener("pointermove", ({ screenX, screenY }) => {
  // The engine also says that the pointer moved when something changes under it.
  const former = place;
  place = `${screenX},${screenY}`;
  if (place !== former) wake();
});
for (const gesture of ["pointerdown", "wheel", "keydown", "focus"]) {
  window.addEventListener(gesture, wake, { capture: true, passive: true });
}
wake();

/** Nothing moves in a window that the user is not using: it can be behind another one. */
export const mayMove = () => !isResting && !reduced.matches && state.window?.focused;

/** The icon of the simple style for each drawing of the other one. */
const SYMBOLS = {
  loading: "color-sync",
  searching: "color-sync",
  waiting: "color-sync",
  downloading: "color-download",
  danger: "color-shield",
  asleep: "color-forget",
  plateau: "color-download",
  signet: "color-star",
  cle: "color-keys",
};

const symbol = (name) =>
  h(
    "span",
    { class: "symbol", key: `symbol-${name}` },
    name === "idle" ? h("img", { src: "art/logo.png", alt: "" }) : icon(SYMBOLS[name] ?? "color-question"),
  );

/** `width` and `height` are counted in cells. */
export function drawing(name, width, height, { isSmall = false, isStill = false, ...props } = {}) {
  const { class: extra = "", ...rest } = props;
  return h("img", {
    class: `drawing ${isSmall ? "is-small" : ""} ${extra}`,
    src: `art/${name}${isStill || !mayMove() ? "-still" : ""}.png`,
    alt: "",
    vars: { "--width": width, "--height": height },
    ...rest,
  });
}

/**
 * What the browser is doing, in one stroke. `mood`: idle, loading, searching, downloading, error,
 * nothing, waiting, danger or asleep.
 */
export const stroke = (mood, props) =>
  isSimple()
    ? symbol(mood)
    : drawing(`trait-${mood}`, 36, 28, { class: "is-stroke", key: `trait-${mood}`, ...props });

/** What a list without anything holds: plateau, signet or cle. */
export const emblem = (name, props) =>
  isSimple() ? symbol(name) : drawing(`trait-${name}`, 26, 24, { key: name, ...props });

/** The hills at the bottom of a page. */
export const coast = () => h("div", { class: "coast", "aria-hidden": "true", key: "coast" });
