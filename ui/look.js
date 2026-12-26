// The style of the interface, and the colour that the user chose for the simple one. Brume gives the shades.

import { state } from "./bridge.js";

export const isSimple = () => state.settings?.style === "simple";

const NAMES = {
  text: "--lamp",
  fill: "--lamp-fill",
  strong: "--lamp-strong",
  on: "--on-lamp",
  soft: "--lamp-soft",
  edge: "--lamp-edge",
};

/** Whether this button is in the bar. The other style always shows its own. */
export const hasButton = (name) => !isSimple() || state.settings.barButtons.includes(name);

/** A small window only has room for the icons. The same width is in `ui/css/simple/bars.css`. */
export const isColumnNarrow = () => state.settings.sidebarCollapsed || innerWidth <= 640;

let former = null;

export function applyLook() {
  const shades = isSimple() ? state.settings.shades : null;
  const { tabHeight } = state.settings;
  const wanted = JSON.stringify([state.settings.style, tabHeight, shades]);
  if (wanted === former) return;
  former = wanted;
  const { style, dataset } = document.documentElement;
  dataset.style = state.settings.style;
  style.setProperty("--tab-height", `${tabHeight}px`);
  for (const [part, name] of Object.entries(NAMES)) {
    if (shades) style.setProperty(name, `light-dark(${shades[0][part]}, ${shades[1][part]})`);
    else style.removeProperty(name);
  }
}
