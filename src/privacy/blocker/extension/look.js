// Tells the browser what would be lost if it stopped the page, or the process that draws it. Runs apart
// from the scripts of the page, in every frame.
"use strict";

const MAX_STORAGE = 1_000_000;

let lastUse = -Infinity;
for (const name of ["pointermove", "pointerdown", "wheel", "keydown"]) {
  addEventListener(name, () => (lastUse = performance.now()), { capture: true, passive: true });
}

function readStorage() {
  try {
    const storage = JSON.stringify(Object.entries(sessionStorage));
    return storage.length < MAX_STORAGE ? storage : null;
  } catch {
    // Such a page cannot keep anything.
    return "[]";
  }
}

/** Films that can be started again from their file. */
const films = new WeakSet();

/** The graphics card holds the drawings of the scripts, and decodes the films. */
function isLost(element) {
  if (element.localName === "canvas") return true;
  if (!element.videoWidth) return false;
  const isHeard = !element.paused && !element.muted && element.volume > 0;
  // Only the page can give again a film that it makes piece by piece.
  if (isHeard || !element.currentSrc.startsWith("http") || element.getRootNode() !== document) return true;
  films.add(element);
  return false;
}

// The process that draws was replaced: the film goes on from the same place, without an error for the page.
addEventListener(
  "error",
  (event) => {
    const film = event.target;
    if (!films.delete(film) || film.error?.code !== MediaError.MEDIA_ERR_DECODE) return;
    event.stopImmediatePropagation();
    const { currentTime, paused, playbackRate } = film;
    film.load();
    film.currentTime = currentTime;
    film.playbackRate = playbackRate;
    if (!paused) film.play().catch(() => {});
  },
  true,
);

/** Only the place of the page itself can be given back. The menu on a side does not count. */
const isMoved = (element) =>
  element.scrollTop > 0 &&
  element !== document.scrollingElement &&
  element.clientHeight > innerHeight / 2 &&
  element.clientWidth > innerWidth / 2;

globalThis.look = () => {
  const shown = [];
  let isMovedInside = window !== top && window.scrollY > 0;
  let isAsking = false;
  const search = (root) => {
    shown.push(...root.querySelectorAll("audio, video, canvas"));
    isAsking ||= globalThis.asksSecret(root);
    for (const element of root.querySelectorAll("*")) {
      // The parts of a drawing are refused.
      if (!(element instanceof HTMLElement)) continue;
      isMovedInside ||= isMoved(element);
      const shadow = chrome.dom.openOrClosedShadowRoot(element);
      if (shadow) search(shadow);
    }
  };
  search(document);
  // A call shows a stream instead of a file.
  const isPlaying = (one) => one.paused === false && !one.ended || one.srcObject;
  return {
    isBusy: shown.some(isPlaying) || globalThis.hasTyped() || globalThis.isUndecided(),
    isTyped: globalThis.hasTyped(),
    draws: shown.map(isLost).includes(true),
    quiet: Math.min(performance.now() - lastUse, Number.MAX_SAFE_INTEGER),
    hasOpener: window.opener !== null,
    x: window.scrollX,
    y: window.scrollY,
    // Without the network, no page can come back.
    isUnique:
      globalThis.isLate ||
      !navigator.onLine ||
      isMovedInside ||
      isAsking ||
      shown.some(globalThis.isHalfPlayed) ||
      globalThis.hasWorked(shown.some((one) => one.localName === "canvas")),
    storage: window === top ? readStorage() : null,
  };
};
