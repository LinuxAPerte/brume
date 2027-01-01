// The pages behind the two buttons at the top, with a right click: the nearest first.

import { send, view } from "./bridge.js";
import { menu } from "./menus.js";
import { closePanel } from "./panels.js";

export function visitsMenu() {
  const { isBack, pages } = view.panel;
  const button = document.getElementById(isBack ? "back-button" : "forward-button")?.getBoundingClientRect();
  if (!button) return null;
  return menu(
    "visits",
    { x: button.left, y: button.bottom + 4 },
    closePanel,
    pages.map(({ title, address, step }) => ({
      id: step,
      label: title || address,
      icon: "globe",
      run: () => send("go-to-visit", { step }),
    })),
  );
}
