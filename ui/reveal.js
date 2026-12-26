// Another theme, or another style, opens in a circle from the choice in use.

import { mayMove } from "./art.js";
import { setting, state } from "./bridge.js";
import { isSimple } from "./look.js";
import { keepPresses } from "./presses.js";

const OPENING = 480;
/** Milliseconds given to Brume to apply the choice. Nothing is drawn meanwhile. */
const PATIENCE = 300;
const STEP = 10;

const dark = matchMedia("(prefers-color-scheme: dark)");
const look = () => `${dark.matches} ${document.documentElement.dataset.style}`;

/** The theme of Windows is not known here: the wait only ends sooner if it changes something. */
const changesNothing = (name, value) =>
  value === state.settings[name] || (name === "theme" && value !== "system" && (value === "dark") === dark.matches);

export async function reveal(name, value) {
  if (!document.startViewTransition || !mayMove() || changesNothing(name, value)) return setting(name, value);
  const former = look();
  const origin = document.activeElement?.closest("label") ?? document.body;
  const box = origin.getBoundingClientRect();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const transition = document.startViewTransition(async () => {
    setting(name, value);
    // The frames are stopped, and what waits for one would never come.
    for (let time = 0; time < PATIENCE && look() === former; time += STEP) {
      await new Promise((done) => setTimeout(done, STEP));
    }
  });
  keepPresses(transition, box);
  // It is refused when the window is hidden, and the choice is applied all the same.
  if (!(await transition.ready.then(() => true, () => false))) return;
  if (look() === former) return transition.skipTransition();
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  document.documentElement.animate(
    { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
    {
      duration: OPENING,
      easing: isSimple() ? "cubic-bezier(0.4, 0, 0.2, 1)" : "steps(14)",
      pseudoElement: "::view-transition-new(root)",
    },
  );
}
