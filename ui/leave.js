// What goes away fades where it was, next to the interface that is drawn, which is already the next one.

import { mayMove } from "./art.js";

const TIMING = { duration: 120, easing: "ease-out", fill: "forwards" };
let seen = [];

/** Called before the interface is drawn, with what may not be there after. */
export function remember(elements) {
  if (!mayMove()) return;
  // What was typed, a password maybe, goes away at once.
  const isKept = (dom) => !dom.querySelector("input, textarea");
  for (const dom of [...elements].filter(isKept)) seen.push({ dom, parent: dom.parentElement, box: dom.getBoundingClientRect() });
}

/** What scrolled out of its list would show over the rest. */
function isInside(box, parent) {
  const list = parent.closest(".tabs")?.getBoundingClientRect();
  return !list || (box.left >= list.left - 1 && box.right <= list.right + 1 && box.top >= list.top - 1 && box.bottom <= list.bottom + 1);
}

/** Called once it is drawn. */
export function fadeGone() {
  const gone = seen.filter(({ dom, parent, box }) => !dom.isConnected && parent.isConnected && box.width && isInside(box, parent));
  seen = [];
  for (const { dom, parent, box } of gone) {
    const { tab } = dom.dataset;
    if (tab && document.querySelector(`.frame [data-tab="${tab}"]`)) continue;
    delete dom.dataset.tab;
    dom.dataset.gone = "";
    dom.inert = true;
    dom.ariaHidden = "true";
    for (const side of ["left", "top", "width", "height"]) dom.style[side] = `${box[side]}px`;
    parent.append(dom);
    dom.animate({ opacity: [1, 0], scale: [1, 0.96] }, TIMING).finished.finally(() => dom.remove());
  }
}
