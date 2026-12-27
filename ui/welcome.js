// The first time that Brume opens, and the first time of each version: a brush of mist writes the logo, then the page appears
// and the logo goes to its place in it. A key or a click ends it, and still does what it was meant to do.

import { mayMove } from "./art.js";
import { setting, state } from "./bridge.js";
import { h, render } from "./dom.js";
import { t } from "./i18n.js";
import { isSimple } from "./look.js";
import { TIMES, mist, prepare } from "./mist.js";

/** Cells of the drawing of the letter. */
const SIDE = 128;
/** Seconds: the brush uncovers the text while it writes the letter. */
const NAME = 1.5;
/** Milliseconds that the letter takes to go to its place. */
const FLIGHT = 700;
/** The longest frame, in seconds: a computer that stops for a moment makes the opening longer, and does not cut it. */
const LONGEST = 0.05;
/** Milliseconds after which a computer has something better to do. */
const PATIENCE = 8000;
/** Milliseconds without a new size, after which a window has settled. */
const CALM = 100;

let isDone = false;

/** Called after each drawing. A window that is behind another one keeps its welcome for later. */
export function welcome() {
  const { welcomed, arrived, version } = state.settings;
  const isSeen = welcomed && arrived === version;
  if (isDone || isSeen || state.page?.kind !== "new-tab" || !state.window.focused) return;
  isDone = true;
  setting("welcomed", true);
  if (!mayMove()) return;
  play(welcomed ? t("newtab.updated", { version }) : t("newtab.welcome"));
}

/** The middle of the letter and its side, in whole cells for the style that shows them. */
function placeOfLetter() {
  const wanted = Math.min(innerHeight * 0.48, innerWidth * 0.42);
  const cell = isSimple() ? null : Math.max(Math.round((wanted * devicePixelRatio) / SIDE), 1) / devicePixelRatio;
  const whole = (length) => (cell ? Math.round(length / cell) * cell : Math.round(length));
  return { cell, box: { x: whole(innerWidth / 2), y: whole(innerHeight * 0.45), side: cell ? cell * SIDE : whole(wanted) } };
}

/** Where the page shows the letter: an image in one style, a drawing before the name in the other one. */
function placeInPage(title) {
  const image = title.querySelector("img").getBoundingClientRect();
  if (image.width) return image;
  const { width, height } = getComputedStyle(title, "::before");
  const [line, name] = [title.getBoundingClientRect(), title.querySelector("span").getBoundingClientRect()];
  const left = name.left - parseFloat(getComputedStyle(title).columnGap) - parseFloat(width);
  return { left, top: line.top + (line.height - parseFloat(height)) / 2, width: parseFloat(width) };
}

async function play(text) {
  const veil = document.createElement("div");
  veil.className = "arrival";
  render(veil, [
    h("canvas", { key: "mist" }),
    h("i", { class: "arrival-letter", key: "letter" }),
    h("p", { role: "status", key: "text" }, text),
  ]);
  const [canvas, letter] = veil.children;
  const gestures = new AbortController();
  const { signal } = gestures;
  let end = () => gestures.abort();
  for (const gesture of ["pointerdown", "keydown"]) addEventListener(gesture, () => end(), { capture: true, signal });

  const card = await prepare(canvas);
  const title = document.querySelector(".new-tab-logo");
  if (signal.aborted || !title) {
    gestures.abort();
    return card?.end();
  }
  document.body.append(veil);
  veil.classList.toggle("is-plain", !card);

  let scene, size, lengths;
  let [time, moved] = [0, 0];
  const lay = () => {
    const { cell, box } = placeOfLetter();
    size = [innerWidth, innerHeight];
    lengths = { x: box.x - box.side / 2, y: box.y - box.side / 2, side: box.side };
    for (const [name, length] of Object.entries(lengths)) veil.style.setProperty(`--${name}`, `${length}px`);
    if (cell) [canvas.style.width, canvas.style.height] = size.map((side) => `${Math.ceil(side / cell) * cell}px`);
    scene = card && mist(card, box, cell, matchMedia("(prefers-color-scheme: dark)").matches);
    // A slow computer gets ready before the clock starts.
    scene?.draw();
    [time, moved] = [0, 0];
  };
  lay();

  // The page has its own letter once this one has arrived.
  let waiting = title.animate({ opacity: [1, 0] }, { duration: 200, fill: "forwards" });
  const open = () => {
    veil.classList.add("is-open");
    const { left, top, width } = placeInPage(title);
    const there = `translate(${left - lengths.x}px, ${top - lengths.y}px) scale(${width / lengths.side})`;
    letter.animate({ transform: ["none", there] }, { duration: FLIGHT, easing: "cubic-bezier(0.6, 0, 0.12, 1)", fill: "forwards" });
    letter.animate({ opacity: [1, 0] }, { delay: FLIGHT, duration: 120, fill: "forwards" });
    waiting.cancel();
    waiting = title.animate({ opacity: [0, 0, 1], offset: [0, 1 - 90 / FLIGHT, 1] }, FLIGHT);
  };
  end = () => {
    if (signal.aborted) return;
    gestures.abort();
    waiting.cancel();
    veil.animate({ opacity: 0 }, { duration: 150, fill: "forwards" }).finished.finally(() => {
      veil.remove();
      card?.end();
    });
  };
  // A window that has just appeared may still take its size, or say it twice.
  const resize = () => {
    if (innerWidth === size[0] && innerHeight === size[1]) return;
    if (time > TIMES.write) end();
    else moved = performance.now();
  };
  addEventListener("resize", resize, { signal });

  const start = performance.now();
  let before = start;
  const next = () => {
    if (signal.aborted) return;
    const now = performance.now();
    if (moved && now - moved > CALM) lay();
    if (!moved) time += Math.min((now - before) / 1000, LONGEST);
    before = now;
    if (time > TIMES.end || now - start > PATIENCE) return end();
    while (scene && scene.time < time) scene.advance();
    // The mist stops drawing the letter in the very frame where the element shows it.
    const moment = scene?.time ?? time;
    if (moment >= NAME) veil.classList.add("is-named");
    if (moment >= TIMES.open && !veil.classList.contains("is-open")) open();
    scene?.draw();
    requestAnimationFrame(next);
  };
  next();
}
