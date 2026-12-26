// The script that puts a page back where the user left it, without a browser: time and drawing are chosen here.

import { equal } from "node:assert/strict";
import { readFileSync } from "node:fs";

const file = readFileSync(`${process.argv[2]}/../src/engine/scroll.js`, "utf8");
const place = (0, eval)(file.slice(file.indexOf("(x, y) =>")));

let now = 0;
let waiting = [];
let isDrawn = false;
let listeners = {};
Date.now = () => now;
globalThis.setTimeout = (then, delay) => waiting.push({ then, time: now + delay });
globalThis.requestAnimationFrame = (then) => setTimeout(then, 16);
globalThis.performance = { getEntriesByName: () => (isDrawn ? [{}] : []) };
globalThis.scrollTo = ({ left, top }) => ([globalThis.scrollX, globalThis.scrollY] = [left, top]);
globalThis.addEventListener = (kind, then) => (listeners[kind] = then);
globalThis.removeEventListener = (kind) => delete listeners[kind];

/** A page that has just arrived must go back to 400. Says when the script has answered, and where the page is in the end. */
async function play({ readyState = "complete", events }) {
  [now, waiting, isDrawn, listeners] = [0, [], false, {}];
  Object.assign(globalThis, { scrollX: 0, scrollY: 0, document: { readyState } });
  for (const [time, then] of events) setTimeout(then, time);
  let answer = null;
  place(0, 400).then(() => (answer = now));
  while (waiting.length > 0) {
    equal(now < 60_000, true, "it never ends");
    waiting.sort((one, other) => one.time - other.time);
    const next = waiting.shift();
    now = next.time;
    next.then();
    await null;
  }
  return { answer, place: scrollY, listens: Object.keys(listeners).length };
}

const draw = () => (isDrawn = true);
const slide = () => (globalThis.scrollY = 3000);
const finish = () => (document.readyState = "complete");
const wheel = () => {
  listeners.wheel?.();
  slide();
};

const late = await play({ events: [[250, draw]] });
equal(late.answer >= 250 && late.answer < 400, true, `whole, then drawn at 250: answered at ${late.answer}`);
equal(late.place, 400);

const still = await play({ events: [[300, slide]] });
equal(still.place, 3000, "a whole page moves by itself, and is never drawn: it is left alone");

const long = await play({ readyState: "loading", events: [[50, draw], [120, slide], [350, finish]] });
equal(long.place, 400, "a page that still arrives is put back");

const moved = await play({ readyState: "loading", events: [[300, wheel], [900, finish]] });
equal(moved.place, 3000, "the user has moved it");
equal(moved.answer !== null && moved.answer < 500, true, `the user has moved it: answered at ${moved.answer}`);

for (const { listens } of [late, still, long, moved]) equal(listens, 0, "it listens to nothing once it has ended");
