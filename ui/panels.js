// Panels above the page: only one is open at a time, and a click elsewhere closes it.

import { change, send, view } from "./bridge.js";
import { h } from "./dom.js";
import { mayTakeKeyboard } from "./writing.js";

let opener = null;

/** Panels that show what other pages look like. */
const WITH_PREVIEWS = ["overview", "group-list", "tab-look"];

export function openPanel(name, data = {}) {
  if (!view.panel) opener = document.activeElement;
  change({ panel: { name, ...data } });
  // Once the browser knows that the panel is open.
  if (WITH_PREVIEWS.includes(name)) setTimeout(() => send("previews"), 60);
}

export function togglePanel(name) {
  if (view.panel?.name === name) closePanel();
  else openPanel(name);
}

export function closePanel() {
  if (!view.panel) return;
  change({ panel: null });
  // The browser gives the keyboard to the page if there is one.
  opener?.isConnected && opener.focus();
  opener = null;
}

/**
 * Everything behind a panel. Behind a question of a page, only the page: the tabs and the window
 * can still be closed, even if the page asks again and again.
 */
export function backdrop(onclose, { isDim = false, ofPage = false, key = "backdrop" } = {}) {
  const page = document.getElementById("content")?.getBoundingClientRect();
  const [top, start] = ofPage && page ? [page.top, page.left] : [0, 0];
  const { clientWidth, clientHeight } = document.documentElement;
  return h("div", {
    class: `backdrop ${isDim ? "is-dim" : ""}`,
    vars: {
      "--top": `${top}px`,
      "--start": `${start}px`,
      "--page": page && `${page.top - top}px ${clientWidth - page.right}px ${clientHeight - page.bottom}px ${page.left - start}px`,
    },
    key,
    onpointerdown: onclose,
    // The focus stays where it is.
    onmousedown: (event) => event.preventDefault(),
    oncontextmenu: (event) => {
      event.preventDefault();
      onclose();
    },
  });
}

/** Tab stays in the panel and Escape closes it. */
export function keepFocus(onclose) {
  return (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    } else if (event.key === "Tab" && !event.ctrlKey) {
      const items = [...event.currentTarget.querySelectorAll(FOCUSABLE)];
      const edge = event.shiftKey ? items[0] : items.at(-1);
      if (document.activeElement === edge || !event.currentTarget.contains(document.activeElement)) {
        event.preventDefault();
        (event.shiftKey ? items.at(-1) : items[0])?.focus();
      }
    }
  };
}

const FOCUSABLE = "button:not(:disabled), input:not(:disabled), a[href], select, [tabindex='0']";

/**
 * Panel under the element `anchor`, aligned with its `start` or its `end`, or above it at the bottom of the window. Without this
 * element, or when the full screen hides it, the panel is in the middle of the page.
 */
export function popover(
  { anchor, align = "end", label, onclose = closePanel, onoutside = onclose, ofPage, vars, ...props },
  ...content
) {
  const button = document.getElementById(anchor);
  const isSeen = button?.getClientRects().length > 0;
  const box = isSeen && (button.closest(".address-box") ?? button).getBoundingClientRect();
  const bar = button?.closest(".toolbar, .dock") ?? button;
  const width = document.documentElement.clientWidth;
  const page = document.getElementById("content").getBoundingClientRect();
  const place = bar?.getBoundingClientRect();
  const isRaised = isSeen && box.top > innerHeight / 2;
  let position = { "--middle": `${page.left + page.width / 2}px` };
  if (isRaised) position = { "--start": `${place.left}px`, "--bottom": `${innerHeight - place.top + 8}px` };
  else if (box) {
    position = {
      "--top": `${place.bottom}px`,
      "--start": align === "start" ? `${box.left}px` : "auto",
      "--end": align === "end" ? `${width - box.right}px` : "auto",
    };
  }
  return [
    backdrop(onoutside, { ofPage, isDim: !box }),
    h(
      "section",
      {
        role: "dialog",
        "aria-label": label,
        tabindex: "-1",
        autofocus: !ofPage || mayTakeKeyboard(),
        key: `panel-${label}`,
        vars: { ...position, ...vars },
        onkeydown: keepFocus(onclose),
        ...props,
        class: `popover ${isRaised ? "is-raised" : box ? "" : "is-centred"} ${props.class ?? ""}`,
      },
      content,
    ),
  ];
}
