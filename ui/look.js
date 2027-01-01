// The style of the interface, its colour and its cells. Brume gives the shades.

import { state } from "./bridge.js";

export const isSimple = () => state.settings?.style === "simple";

const NAMES = {
  text: "--lamp",
  fill: "--lamp-fill",
  strong: "--lamp-strong",
  on: "--on-lamp",
  soft: "--lamp-soft",
  deep: "--lamp-deep",
  edge: "--lamp-edge",
};

/** Sides of a cell of the lines, then of the drawings, and size of the whole interface: see `LARGE` in `src/app/layout.rs`. */
const CELLS = { fine: [1, 2, 1], normal: [2, 2, 1], large: [3, 3, 1.2] };
const cells = () => (isSimple() ? [1, 1, 1] : CELLS[state.settings.cellSize]);

/** How much larger the engine shows the interface. Brume counts without it. */
export const zoom = () => cells()[2];

/** The cells and the letters cover whole pixels of the screen at any scale of Windows. */
export function fitCells() {
  const { style } = document.documentElement;
  document.documentElement.toggleAttribute("data-narrow", isWindowNarrow());
  const [line, dot, larger] = cells();
  const scale = devicePixelRatio / larger;
  style.setProperty("--cell", `${Math.round(line * scale) / devicePixelRatio}px`);
  style.setProperty("--dot", `${Math.round(dot * scale) / devicePixelRatio}px`);
  style.setProperty("--point", `${1 / devicePixelRatio}px`);
}

/** Whether this button is in the bar. */
export const hasButton = (name) => state.settings.barButtons.includes(name);

/** A small window only has room for the icons. */
const isWindowNarrow = () => innerWidth <= (isSimple() ? 640 : 760);
export const isColumnNarrow = () => state.settings.sidebarCollapsed || isWindowNarrow();

/** What asks for bars that nothing is seen through. */
const PLAIN = ["(prefers-reduced-transparency: reduce)", "(prefers-contrast: more)", "(forced-colors: active)"].map((query) => matchMedia(query));

function fitGlass() {
  const isSolid = state.settings.savesEnergy || PLAIN.some((query) => query.matches);
  document.documentElement.toggleAttribute("data-solid", isSolid);
}

for (const query of PLAIN) query.addEventListener("change", fitGlass);

let former = null;

export function applyLook() {
  fitGlass();
  const { shades, tabHeight, letters, glass } = state.settings;
  const wanted = JSON.stringify([state.settings.style, tabHeight, letters, glass, shades]);
  if (wanted === former) return;
  former = wanted;
  const { style, dataset } = document.documentElement;
  dataset.style = state.settings.style;
  dataset.letters = letters;
  style.setProperty("--tab-height", `${tabHeight}px`);
  style.setProperty("--tinted", glass / 100);
  for (const [part, name] of Object.entries(NAMES)) {
    if (shades[0][part]) style.setProperty(name, `light-dark(${shades[0][part]}, ${shades[1][part]})`);
    else style.removeProperty(name);
  }
}
