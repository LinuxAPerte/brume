// The button that gives something, without a browser: the time and the order of what happens are chosen here.

import { deepEqual } from "node:assert/strict";
import { pathToFileURL } from "node:url";

const listeners = [];
let now = 0;
let waiting = [];
globalThis.window = globalThis;
globalThis.chrome = { webview: { postMessage() {}, addEventListener() {} } };
globalThis.addEventListener = (kind, then) => listeners.push([kind, then]);
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.performance = { now: () => now };
globalThis.requestAnimationFrame = (then) => then();
globalThis.ResizeObserver = class {
  observe() {}
};
globalThis.setTimeout = (then, delay) => waiting.push([now + delay, then]);
Object.defineProperty(globalThis, "navigator", { value: { language: "en" } });
let button = null;
globalThis.document = {
  documentElement: {},
  addEventListener() {},
  querySelectorAll: () => [button],
};

const { givingButton, watchGivingButtons } = await import(new URL("giving.js", pathToFileURL(`${process.argv[2]}/`)));

/** Goes to this moment, and does what was planned until then. */
function goTo(moment) {
  while (true) {
    const [next] = waiting.filter(([time]) => time <= moment).sort(([a], [b]) => a - b);
    if (!next) break;
    waiting.splice(waiting.indexOf(next), 1);
    now = next[0];
    next[1]();
  }
  now = moment;
}

/** `play` gets the gestures; `ahead` is how much the clock of the events is ahead of the one of the page. */
function given(play, ahead = 0) {
  let count = 0;
  now = 0;
  waiting = [];
  const { props } = givingButton("Allow", "1 camera", () => (count += 1));
  button = {
    offsetLeft: 0,
    offsetTop: 0,
    offsetWidth: 80,
    offsetParent: null,
    textContent: "Allow",
    disabled: false,
    isConnected: true,
    dataset: { gives: "1 camera" },
    setAttribute() {},
    closest: () => null,
  };
  watchGivingButtons();
  const send = (kind, moment, more) => {
    const event = { currentTarget: button, timeStamp: moment + ahead, pointerType: "mouse", ...more };
    listeners.filter(([name]) => name === kind).forEach(([, then]) => then(event));
    props[`on${kind}`]?.(event);
  };
  play({
    /** It happens at a moment, and the page hears of it later. */
    key: (moment, heard = moment) => {
      goTo(heard);
      send("keydown", moment, { key: "Enter", repeat: false, preventDefault() {} });
      send("click", moment, { detail: 0 });
    },
    click: (moment, heard = moment) => {
      goTo(heard);
      send("pointerdown", moment);
      send("click", moment, { detail: 1 });
    },
    move: (moment, x) => {
      goTo(moment);
      send("pointermove", moment, { screenX: x, screenY: 0 });
    },
    goTo,
  });
  goTo(now + 10_000);
  return count;
}

const results = {
  "a key, long after the question": given(({ key }) => key(1600)),
  "a key that comes too early": given(({ key }) => key(1400)),
  "a key just after a click": given(({ click, key }) => (click(3000), key(3100))),
  "a key heard before the click that came first": given(({ click, key }) => (key(3100, 3200), click(3000, 3212))),
  "the same, on a very busy machine": given(({ click, key }) => (key(3100, 3200), click(3000, 3300))),
  "a key, then another question at the same place": given(({ key, goTo }) => {
    key(3000);
    goTo(3050);
    button.dataset.gives = "2 microphone";
    watchGivingButtons();
  }),
  "a key, then no question any more": given(({ key, goTo }) => (key(3000), goTo(3050), (button.isConnected = false))),
  "a mouse that moved": given(({ move, click }) => (move(100, 0), move(200, 20), click(600))),
  "a mouse that moved, too early": given(({ move, click }) => (move(100, 0), move(200, 20), click(400))),
  "a key that comes too early, with a clock ahead": given(({ key }) => key(1400), 800),
  "a mouse that moved, too early, with a clock ahead": given(
    ({ move, click }) => (move(100, 0), move(200, 20), click(400)),
    800,
  ),
  "a click heard late, with a clock ahead": given(
    ({ move, click }) => (move(100, 0), move(200, 20), click(400, 700)),
    800,
  ),
  "a mouse that moved, with a clock ahead": given(({ move, click }) => (move(100, 0), move(200, 20), click(600)), 800),
};
const expected = {
  "a key, long after the question": 1,
  "a key that comes too early": 0,
  "a key just after a click": 0,
  "a key heard before the click that came first": 0,
  "the same, on a very busy machine": 0,
  "a key, then another question at the same place": 0,
  "a key, then no question any more": 0,
  "a mouse that moved": 1,
  "a mouse that moved, too early": 0,
  "a key that comes too early, with a clock ahead": 0,
  "a mouse that moved, too early, with a clock ahead": 0,
  "a click heard late, with a clock ahead": 0,
  "a mouse that moved, with a clock ahead": 1,
};
deepEqual(results, expected);
