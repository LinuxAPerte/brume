// The first time that Brume opens, and the first time of each version: mist comes from the edges and leaves the logo. A key or a click ends it, and still does what
// it was meant to do.

import { mayMove } from "./art.js";
import { setting, state } from "./bridge.js";
import { h, render } from "./dom.js";
import { t } from "./i18n.js";

const BANKS = ["left", "right"].flatMap((side) => [1, 2, 3].map((rank) => `is-${side} is-${rank}`));

let isDone = false;

/** Called after each drawing. A window that is behind another one keeps its welcome for later. */
export function welcome() {
  const { welcomed, arrived, version } = state.settings;
  const isSeen = welcomed && arrived === version;
  if (isDone || isSeen || state.page?.kind !== "new-tab" || !state.window.focused) return;
  isDone = true;
  setting("welcomed", true);
  if (!mayMove()) return;
  const veil = document.createElement("div");
  veil.className = "arrival";
  render(veil, [
    h("i", { class: "arrival-glow", key: "glow" }),
    h("i", { class: "arrival-glow is-second", key: "second" }),
    ...BANKS.map((name) => h("i", { class: `arrival-bank ${name}`, key: name })),
    h("img", { src: "art/logo.png", alt: "", key: "logo" }),
    h("p", { role: "status", key: "text" }, welcomed ? t("newtab.updated", { version }) : t("newtab.welcome")),
  ]);
  const gestures = new AbortController();
  const end = () => {
    gestures.abort();
    veil.animate({ opacity: 0 }, { duration: 150, fill: "forwards" }).finished.finally(() => veil.remove());
  };
  for (const gesture of ["pointerdown", "keydown"]) addEventListener(gesture, end, { capture: true, signal: gestures.signal });
  veil.addEventListener("animationend", ({ target }) => target === veil && end());
  document.body.append(veil);
}
