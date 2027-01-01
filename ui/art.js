// The strokes of mist and the hills. Each stroke is an animated image next to a still one.

import { refresh, send, state } from "./bridge.js";
import { h } from "./dom.js";
import { isSimple } from "./look.js";
import { icon } from "./parts.js";

const reduced = matchMedia("(prefers-reduced-motion: reduce)");
reduced.addEventListener("change", refresh);

/** Milliseconds without a gesture before the drawings stop: a window that nobody touches must cost nothing. */
const REST = 15_000;
let isResting = false;
let rest = null;
/** When the last gesture was made. */
let woken = 0;

/** The user made a gesture, or something else is shown. */
export function wake() {
  woken = performance.now();
  clearTimeout(rest);
  rest = setTimeout(() => {
    isResting = true;
    refresh();
  }, REST);
  if (isResting) refresh();
  isResting = false;
}

/** Brume does not stop the drawing of the window under the hand of the user. */
const TELL_AGAIN = 2000;
let told = -TELL_AGAIN;

function touch() {
  wake();
  const now = performance.now();
  if (now - told < TELL_AGAIN) return;
  told = now;
  send("touched");
}

let place = "";
window.addEventListener("pointermove", ({ screenX, screenY }) => {
  // The engine also says that the pointer moved when something changes under it.
  const former = place;
  place = `${screenX},${screenY}`;
  if (place !== former) touch();
});
for (const gesture of ["pointerdown", "wheel", "keydown", "focus"]) {
  window.addEventListener(gesture, touch, { capture: true, passive: true });
}
wake();

/** Nothing moves in a window that the user is not using: it can be behind another one. */
const isLookedAt = () => !reduced.matches && state.window?.focused;
export const mayMove = () => !isResting && isLookedAt();

/** The icon of the simple style for each drawing of the other one. */
const SYMBOLS = {
  loading: "color-sync",
  searching: "color-sync",
  waiting: "color-sync",
  downloading: "color-download",
  danger: "color-warning",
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
export const coast = (props) => h("div", { class: "coast", "aria-hidden": "true", key: "coast", ...props });

/** Milliseconds between two pictures of the mist: half of those of the screen are enough for shapes without an edge. */
const STEP = 33;
/** Seconds that the near mist and the far one take to blow along their whole picture, which begins again without a seam. */
const WINDS = { "--near": 105, "--far": 240 };
/** Seconds that the mist takes to rise and fall, and to thicken and thin. They never meet: the same picture does not come back. */
const TIDES = { "--swell": 13, "--breath": 19 };
/** Milliseconds without a gesture before the mist stops. It is what people look at without touching anything. */
const CALM = 60_000;
/** Seconds during which the mist has moved. It goes on from there in the next tab. */
let life = 0;
let last = 0;
let tide = null;

const parts = () => ({
  ...Object.fromEntries(Object.entries(WINDS).map(([name, turn]) => [name, ((life / turn) % 1).toFixed(5)])),
  ...Object.fromEntries(Object.entries(TIDES).map(([name, turn]) => [name, ((1 - Math.cos((2 * Math.PI * life) / turn)) / 2).toFixed(4)])),
});

/** Without a graphics card, on Linux, each picture of the mist would take more than two cores of the processor. */
const isCostly = () => state.settings.savesEnergy || state.settings.hasNoCard;
const mayDrift = () => isSimple() && isLookedAt() && performance.now() - woken < CALM && !isCostly();

function drift() {
  const hills = document.querySelector(".new-tab-page .coast");
  if (!hills || !mayDrift()) {
    clearInterval(tide);
    tide = null;
    return;
  }
  const now = performance.now();
  const passed = Math.min(now - last, 100);
  last = now;
  // A minimized window can still have the keyboard, and the opening ends on a page that waits for it.
  if (document.hidden || document.querySelector(".arrival")) return;
  life += passed / 1000;
  for (const [name, part] of Object.entries(parts())) hills.style.setProperty(name, part);
}

/** The hills of the new tab, whose mist lives as long as somebody is there. */
export function livingCoast() {
  if (mayDrift()) tide ??= setInterval(drift, STEP);
  return coast({ vars: parts() });
}
