// The page may still be loading: it is tried again until it is long enough, or until the user moves it. The
// promise ends once the page is drawn at this place.
(x, y) => {
  const PATIENCE = 10000;
  const end = Date.now() + PATIENCE;
  let isMoved = false;
  // The page is whole and at its place: it is only waited for its drawing, and never moved again.
  let isPlaced = false;
  const events = ["wheel", "keydown", "pointerdown", "touchstart"];
  const stop = () => (isMoved = true);
  for (const name of events) addEventListener(name, stop, { capture: true, passive: true });
  const isDrawn = () => performance.getEntriesByName("first-contentful-paint").length > 0;
  return new Promise((resolve) => {
    const show = () => requestAnimationFrame(() => requestAnimationFrame(resolve));
    const move = () => {
      if (!isMoved && !isPlaced) scrollTo({ left: x, top: y, behavior: "instant" });
      const isThere = isPlaced || (Math.abs(scrollY - y) < 2 && Math.abs(scrollX - x) < 2);
      isPlaced = isThere && document.readyState === "complete";
      const isShown = isMoved || (isThere && isDrawn());
      if (isShown) show();
      if (isMoved || Date.now() > end || (isShown && isPlaced)) {
        for (const name of events) removeEventListener(name, stop, { capture: true });
      } else setTimeout(move, isThere ? 100 : 16);
    };
    move();
  });
}
