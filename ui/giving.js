// The buttons that give something: the camera, a window, what was typed, a file that can harm. A page chooses when such a
// button appears, so it could slide one under a click, or a key, that is already on its way.

import { state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";

/** Milliseconds without any change before the button answers, once the mouse moved over it. */
const PATIENCE = 500;
/** The same for a finger, for the keyboard, and after an answer that came too early. */
const LONG_PATIENCE = 1500;
/** Milliseconds during which a click can still take back the answer of a key: WebKit can give the key to the page before the
 * click that came first. It was at most 12 milliseconds late, on a busy machine. */
const DOUBT = 150;
/** Pixels: a hand that clicks quickly shakes a little. */
const MOVE = 8;

/** What is known of each button since it last changed. */
const known = new WeakMap();
let wasFocused = true;
/** How much the clock of the gestures is ahead of the one of the page: up to 2.6 seconds in WebKit, and another number at
 * each start. Nothing is heard before it happens, so the largest difference is the closest one. */
let ahead = 0;
for (const kind of ["pointermove", "pointerdown", "keydown"]) {
  addEventListener(kind, ({ timeStamp }) => (ahead = Math.max(ahead, timeStamp - performance.now())), true);
}

/** `gives` says all that is given, and to whom: with another text, the button is another one. */
export function givingButton(label, gives, action, props = {}) {
  return h(
    "button",
    {
      type: "button",
      class: "button",
      onclick: (event) => answer(event, action),
      onpointermove: follow,
      onpointerdown: ({ currentTarget, pointerType }) => {
        const entry = known.get(currentTarget);
        if (entry) entry.isFinger = pointerType === "touch";
      },
      onkeydown: (event) => {
        // A key that is held down is not an answer.
        if (event.repeat && event.key !== "Tab") event.preventDefault();
      },
      ...props,
      "data-gives": gives,
    },
    label,
  );
}

/** Must be called after each drawing. */
export function watchGivingButtons() {
  const isBack = state.window.focused && !wasFocused;
  wasFocused = state.window.focused;
  for (const button of document.querySelectorAll("[data-gives]")) {
    if (!isBack && known.get(button)?.looks === looks(button)) continue;
    startAgain(button, PATIENCE);
    sizes.observe(button);
    say(button, "");
  }
}

// The font that arrives, and the window that changes, draw nothing but move the buttons.
const sizes = new ResizeObserver(measureAgain);
addEventListener("resize", measureAgain);

function measureAgain() {
  if (document.querySelector("[data-gives]")) watchGivingButtons();
}

/** Its place, without the movement of what appears, and its text. */
function looks(button) {
  let [x, y] = [0, 0];
  for (let part = button; part; part = part.offsetParent) {
    x += part.offsetLeft;
    y += part.offsetTop;
  }
  return JSON.stringify([x, y, button.offsetWidth, button.disabled, button.textContent, button.dataset.gives]);
}

function startAgain(button, patience) {
  const entry = { looks: looks(button), patience, since: Infinity, from: null, hasMoved: false, isFinger: false };
  known.set(button, entry);
  button.dataset.waits = "";
  // The time starts once it is on the screen.
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      entry.since = performance.now();
      setTimeout(() => known.get(button) === entry && delete button.dataset.waits, patience);
    }),
  );
}

function follow({ currentTarget, screenX: x, screenY: y }) {
  const entry = known.get(currentTarget);
  if (!entry) return;
  // The first place can be the one of a mouse that did not move.
  entry.from ??= [x, y];
  entry.hasMoved ||= Math.hypot(x - entry.from[0], y - entry.from[1]) >= MOVE;
}

function answer(event, action) {
  if (!mayAnswer(event)) return;
  if (event.detail > 0) return action();
  const button = event.currentTarget;
  const entry = known.get(button);
  // Any other answer, and any other question at this place, has replaced the entry.
  setTimeout(() => button.isConnected && known.get(button) === entry && action(), DOUBT);
}

function mayAnswer({ currentTarget: button, detail, timeStamp }) {
  const entry = known.get(button);
  // The keyboard has no number of clicks.
  const isMouse = detail > 0 && !entry?.isFinger;
  const patience = isMouse ? entry?.patience : LONG_PATIENCE;
  // The time of the hand, and not the one of a computer that is late.
  const isLongThere = entry?.looks === looks(button) && timeStamp - ahead - entry.since >= patience;
  // A mouse that did not move was there before the question.
  const isGiven = isLongThere && (entry.hasMoved || !isMouse);
  // One answer, one gift: the same question can come back at once.
  startAgain(button, LONG_PATIENCE);
  say(button, isGiven ? "" : t(isLongThere ? "ask.still" : "ask.too-soon"));
  return isGiven;
}

/** Below the buttons, where nothing moves because of it. A button that is alone in a bar has no room for it. */
function say(button, text) {
  button.setAttribute("aria-description", text);
  const actions = button.closest(".form-actions");
  if (actions) actions.dataset.says = text;
}
