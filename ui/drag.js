// The tabs that move: the one that is held follows the mouse, and the others glide to their new place.

import { mayMove } from "./art.js";
import { send, state } from "./bridge.js";
import { remember } from "./leave.js";
import { isSimple } from "./look.js";

/** Pixels that the mouse can move while a tab is only being chosen. */
const DRAG_DISTANCE = 5;
/** More new tabs than this come from a session that is given back. */
const FEW = 3;

let held = null;
let former = { order: "", layout: "", pins: 0, count: 0, places: new Map() };
let glides = [];

const isVertical = () => state.settings.tabLayout === "vertical";
const pointerOn = (event) => (isVertical() ? event.clientY : event.clientX);
const TIMING = { duration: 160, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" };
/** The settings show a small Brume, which has tabs too. */
const BAR = ".frame > :is(.sidebar, .tab-strip)";
const strip = () => document.querySelector(`${BAR} .tabs`);
const rowOf = (id) => strip()?.querySelector(`[data-tab="${id}"]`);

/** The rows among which a tab moves: the pinned tabs and the folded groups have their own place. */
function movable() {
  const { list, groups } = state.tabs;
  const hasFixedPlace = ({ dataset }) => {
    const { pin, group } = list.find((tab) => tab.id === Number(dataset.tab)) ?? {};
    const isFolded = groups.some((one) => one.id === group && one.isFolded);
    return pin != null || isFolded;
  };
  return [...strip().querySelectorAll("[data-tab]")].filter((one) => !hasFixedPlace(one));
}

/** Where the row is without its movement, which `getBoundingClientRect` would count. */
function placeOf(row) {
  const size = isVertical() ? row.offsetHeight : row.offsetWidth;
  let start = isVertical() ? -strip().scrollTop : -strip().scrollLeft;
  for (let box = row; box; box = box.offsetParent) start += isVertical() ? box.offsetTop : box.offsetLeft;
  return { start, end: start + size, middle: start + size / 2, size };
}

/** Called when the mouse presses a tab. In the card of a group, it is chosen without being held. */
export function holdTab(event, id) {
  const row = event.currentTarget;
  if (row !== rowOf(id)) return;
  // Where the user sees it: it can still be gliding.
  const box = row.getBoundingClientRect();
  const start = isVertical() ? box.top : box.left;
  held = { id, pointer: event.pointerId, from: pointerOn(event), grab: pointerOn(event) - start, isMoving: false };
  held.index = movable().indexOf(row);
}

/** Puts the held tab under the mouse, between the first place and the last one. */
function follow() {
  const row = rowOf(held.id);
  const rows = movable();
  if (!rows.includes(row)) return letGo();
  const box = strip().getBoundingClientRect();
  const [first, last] = isVertical() ? [box.top, box.bottom] : [box.left, box.right];
  const place = placeOf(row);
  const least = Math.max(first, placeOf(rows[0]).start);
  const most = Math.min(last, placeOf(rows.at(-1)).end) - place.size;
  held.start = Math.max(least, Math.min(most, held.at - held.grab));
  const shift = held.start - place.start;
  row.dataset.held = "";
  row.style.transform = isVertical() ? `translateY(${shift}px)` : `translateX(${shift}px)`;
  return { rows, row, size: place.size };
}

/** A tab gives its place once the held one covers half of it. */
function onpointermove(event) {
  if (event.pointerId !== held?.pointer) return;
  held.at = pointerOn(event);
  if (!held.isMoving) {
    if (Math.abs(held.at - held.from) < DRAG_DISTANCE) return;
    held.isMoving = true;
    for (const glide of rowOf(held.id)?.getAnimations() ?? []) glide.cancel();
    // Not the row: it can be drawn again elsewhere, and would lose the mouse.
    strip().setPointerCapture(event.pointerId);
  }
  const moved = follow();
  if (!moved) return;
  const { rows, row, size } = moved;
  const rank = rows.indexOf(row);
  const isBefore = (one, place) => placeOf(one).middle <= (place < rank ? held.start : held.start + size - 1);
  const index = rows.filter((one, place) => one !== row && isBefore(one, place)).length;
  if (index === held.index) return;
  held.index = index;
  send("move-tab", { id: held.id, index });
}

function letGo() {
  if (!held) return;
  const row = rowOf(held.id);
  held = null;
  if (row?.dataset.held !== "") return;
  const { transform } = row.style;
  row.style.transform = "";
  delete row.dataset.held;
  if (mayMove()) row.animate({ transform: [transform, "none"] }, TIMING);
}

document.addEventListener("pointermove", onpointermove);
for (const end of ["pointerup", "pointercancel", "lostpointercapture"]) document.addEventListener(end, letGo);
document.addEventListener("keydown", (event) => event.key === "Escape" && letGo(), { capture: true });

/** What has a place in the list, by a name that stays the same when it is drawn again. */
function places() {
  const found = new Map();
  for (const row of document.querySelectorAll(`${BAR} :is([data-tab], .group-head, .new-tab)`)) {
    const name = row.dataset.tab ?? row.parentElement.dataset.group ?? "new";
    const { left, top } = row.getBoundingClientRect();
    found.set(name, { row, left, top });
  }
  return found;
}

/** Called before the interface is drawn. */
export function beforeTabs() {
  const { list, groups } = state.tabs;
  const order = JSON.stringify([list.map((tab) => [tab.id, tab.group, tab.pin]), groups.map((one) => [one.id, one.isFolded])]);
  const layout = `${state.settings.style} ${state.settings.tabLayout}`;
  // Somebody who closes several tabs clicks again at the same place: the next cross must already be there.
  const isClosing = list.length < former.count && strip()?.matches(":hover");
  const isChanged = order !== former.order && layout === former.layout;
  if (isChanged) remember(document.querySelectorAll(`${BAR} [data-tab]`));
  // At the top, a tab that is pinned becomes an icon: all the others go far, and the mouse must find them at once.
  const pins = list.filter((tab) => tab.pin !== null).length;
  const isShrinking = isSimple() && !isVertical() && pins !== former.pins;
  const mustGlide = isChanged && !isClosing && !isShrinking && mayMove();
  former = { order, layout, pins, count: list.length, places: mustGlide ? places() : new Map() };
}

/** Called once it is drawn: what changed its place comes from the former one. */
export function afterTabs() {
  if (former.places.size) {
    for (const glide of glides) glide.cancel();
    const now = places();
    const isNew = ([name]) => !former.places.has(name);
    const mayAppear = [...now].filter(isNew).length <= FEW;
    glides = [...now].map(([name, { row, left, top }]) => {
      if (Number(name) === held?.id) return null;
      const before = former.places.get(name);
      if (!before) return mayAppear ? row.animate({ opacity: [0, 1], scale: [0.92, 1] }, TIMING) : null;
      const [x, y] = [before.left - left, before.top - top];
      return Math.abs(x) + Math.abs(y) < 1 ? null : row.animate({ translate: [`${x}px ${y}px`, "0 0"], zIndex: [0, 0] }, TIMING);
    });
    glides = glides.filter(Boolean);
    former.places.clear();
  }
  if (held?.isMoving) follow();
}
