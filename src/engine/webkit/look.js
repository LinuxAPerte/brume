// Runs in the page, apart from its scripts, when the browser wants to put it away.
(() => {
  const MAX_STORAGE = 1_000_000;
  const readStorage = () => {
    try {
      const storage = JSON.stringify(Object.entries(sessionStorage));
      return storage.length < MAX_STORAGE ? storage : null;
    } catch {
      // Such a page cannot keep anything.
      return "[]";
    }
  };
  // The blocker is not in the pages of an extension: nobody knows what was typed there, and the tab stays awake.
  if (!globalThis.hasTyped) {
    return JSON.stringify({ isTyped: false, isBusy: true, hasOpener: false, x: scrollX, y: scrollY, isUnique: true, storage: readStorage() });
  }
  const media = [];
  let hasCanvas = false;
  let isMovedInside = false;
  let isAsking = false;
  // Only the place of the page itself can be given back. The menu on a side does not count.
  const isMoved = (element) =>
    element.scrollTop > 0 &&
    element !== document.scrollingElement &&
    element.clientHeight > innerHeight / 2 &&
    element.clientWidth > innerWidth / 2;
  const search = (root) => {
    media.push(...root.querySelectorAll("audio, video"));
    hasCanvas ||= root.querySelector("canvas") !== null;
    isAsking ||= asksSecret(root);
    for (const element of root.querySelectorAll("*")) {
      isMovedInside ||= isMoved(element);
      if (element.shadowRoot) search(element.shadowRoot);
    }
  };
  search(document);
  return JSON.stringify({
    isTyped: hasTyped(),
    // A call shows a stream instead of a file.
    isBusy: hasTyped() || media.some((one) => (!one.paused && !one.ended) || one.srcObject),
    hasOpener: window.opener !== null,
    x: scrollX,
    y: scrollY,
    isUnique: isMovedInside || isAsking || media.some(isHalfPlayed) || hasWorked(hasCanvas),
    storage: readStorage(),
  });
})();
