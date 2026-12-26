// Tells the browser from which site a link is opened in a tab, or a menu is asked: the engine does not say in
// which frame it was. Runs apart from the scripts of the page, in every frame.
"use strict";
{
  function tell(event) {
    const asksTab = event.ctrlKey || event.shiftKey || event.button === 1;
    if (!event.isTrusted || !(asksTab || event.type === "contextmenu")) return;
    const saves = event.composedPath().some((node) => node instanceof HTMLAnchorElement && node.hasAttribute("download"));
    chrome.runtime.sendMessage({ event: "pressed", origin, saves });
  }

  // Before the scripts of the page: they can stop the event, and the engine then follows nothing.
  for (const kind of ["click", "auxclick", "contextmenu"]) addEventListener(kind, tell, true);
}
