// Gives the browser what `links.js` says. Runs after `control.js`, in the same page.
"use strict";

chrome.runtime.onConnect.addListener((port) => {
  port.onMessage.addListener((link) => {
    loseClick();
    post("link", { ...link, tab: port.sender.tab.id });
    port.disconnect();
  });
});
