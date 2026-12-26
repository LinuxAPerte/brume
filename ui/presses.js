// What the mouse does while the engine draws the page twice, for the circle of `reveal.js`: it then gives the mouse to the root of the
// page only. What was meant for an element is kept, and given again in the same order once the circle has ended.

const KINDS = ["pointerdown", "mousedown", "pointermove", "pointerup", "mouseup", "click", "auxclick", "contextmenu"];
const LAST = ["click", "auxclick", "contextmenu"];
const TAKES_KEYS = "button, input, select, textarea, a[href], [tabindex]";
/** Frames given to the engine to see again what is under the mouse, which shows the cross of a tab. */
const FRAMES = 10;

const root = document.documentElement;
const under = ({ clientX, clientY }) => document.elementFromPoint(clientX, clientY);

async function seeAgain(event) {
  for (let frame = 0; frame < FRAMES && !under(event)?.matches(":hover"); frame += 1) {
    await new Promise((done) => requestAnimationFrame(done));
  }
}

/** The circle ends as soon as the mouse leaves `box`, the choice in use, or presses anything. */
export function keepPresses(transition, { left, right, top, bottom }) {
  const end = new AbortController();
  const kept = [];
  let pressed = null;
  let move = null;
  let hasEnded = false;
  let isGivenBack = false;

  function give(event) {
    const target = under(event);
    if (!target || target === root) return;
    if (event.type === "pointerdown") pressed = target;
    // The button was released elsewhere.
    if (event.type.endsWith("click") && !pressed?.contains(target) && !target.contains(pressed)) return;
    const isFree = target.dispatchEvent(new event.constructor(event.type, event));
    if (event.type !== "mousedown" || !isFree) return;
    const field = target.closest(TAKES_KEYS);
    if (field) field.focus();
    else document.activeElement?.blur();
  }

  async function giveBack(first) {
    transition.skipTransition();
    await transition.finished;
    await seeAgain(first);
    isGivenBack = true;
    kept.forEach(give);
    if (kept.some(({ type }) => LAST.includes(type))) end.abort();
  }

  function keep(event) {
    const { type, target, clientX: x, clientY: y } = event;
    if (!event.isTrusted) return;
    if (isGivenBack) {
      // The release may be on the element itself, but its click is for the root, which had the press.
      if (LAST.includes(type) && target === root) give(event);
      if (LAST.includes(type) || type === "pointerdown") end.abort();
      return;
    }
    if (kept.length === 0) {
      if (x < left || x > right || y < top || y > bottom) transition.skipTransition();
      if (type === "pointermove") move = event;
      if (type === "pointerdown") pressed = target;
      if (type === "pointermove" || (target !== root && !hasEnded)) return;
    }
    event.stopImmediatePropagation();
    if (type === "mousedown" || type === "contextmenu") event.preventDefault();
    if (kept.push(event) === 1) giveBack(event);
  }

  for (const kind of KINDS) document.addEventListener(kind, keep, { capture: true, signal: end.signal });
  transition.finished.finally(async () => {
    hasEnded = true;
    // Until then, a press would miss what only shows under the mouse.
    if (move) await seeAgain(move);
    if (kept.length === 0) end.abort();
  });
}
