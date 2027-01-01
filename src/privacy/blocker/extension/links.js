// Tells the browser which link the user opens behind the page, so that its tab waits to be chosen. The engine
// does not say whether a new window comes from a link, a form or a script: here, only a plain link is taken,
// and the engine opens everything else. Runs apart from the scripts of the page.
"use strict";
if (window === top && origin !== "null") {
  /** They do something else than the link around them. */
  const CONTROLS = "button, input, select, textarea, label, summary, area";
  const MAX_TEXT = 300;

  const isBehind = ({ button, ctrlKey, shiftKey, altKey }) =>
    (button === 1 || (button === 0 && ctrlKey)) && !shiftKey && !altKey;

  function linkOf(event) {
    const path = event.composedPath().filter((node) => node instanceof HTMLElement);
    // What was pressed inside is not known.
    if (path.some((node) => chrome.dom.openOrClosedShadowRoot(node) !== node.shadowRoot)) return null;
    const link = path.find((node) => node.matches(`a[href], ${CONTROLS}`));
    const isPlain =
      link instanceof HTMLAnchorElement &&
      ["http:", "https:"].includes(link.protocol) &&
      !link.hasAttribute("download") &&
      !link.isContentEditable;
    return isPlain ? link : null;
  }

  /** The press that it takes is kept in `linkPress`: the page did nothing with it. */
  function follow(event) {
    if (!event.isTrusted || event.defaultPrevented || !isBehind(event)) return;
    const link = linkOf(event);
    if (!link) return;
    let port;
    try {
      port = chrome.runtime.connect({ name: "link" });
    } catch {
      // The extension was started again since this page arrived.
      return;
    }
    event.preventDefault();
    globalThis.linkPress = event;
    const { href } = link;
    const text = link.innerText.trim() || link.ariaLabel || link.title || link.querySelector("[alt]")?.alt || "";
    port.onDisconnect.addListener(() => {
      // Nobody heard: the filters are being replaced.
      if (chrome.runtime.lastError) open(href, "_blank", "noopener");
    });
    port.postMessage({ address: href, text: text.slice(0, MAX_TEXT) });
  }

  for (const kind of ["click", "auxclick"]) {
    addEventListener(
      kind,
      () => {
        // Heard after the scripts of the page, which can use the press for something else.
        removeEventListener(kind, follow);
        addEventListener(kind, follow);
      },
      true,
    );
  }
}

/** The buttons on the side of the mouse. Alone, the engine does not know the pages of a view that was closed. */
addEventListener("mouseup", (event) => {
  const step = { 3: -1, 4: 1 }[event.button];
  if (!step || !event.isTrusted || event.defaultPrevented) return;
  let heard;
  try {
    heard = chrome.runtime.sendMessage({ event: "side", isBack: step < 0 });
  } catch {
    return;
  }
  event.preventDefault();
  heard.catch(() => history.go(step));
});
