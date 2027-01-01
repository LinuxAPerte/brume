// Tells the browser which classes and identifiers a page uses, to hide the elements that the
// filter lists name. Runs apart from the scripts of the page.
"use strict";

// Another document can take the place of this one, then this one can come back as it was.
const DOCUMENT = Math.floor(Math.random() * 2 ** 32);
const known = { classes: new Set(), ids: new Set() };
let fresh = { classes: [], ids: [] };
let waiting = null;

function note(kind, value) {
  if (value && !known[kind].has(value)) {
    known[kind].add(value);
    fresh[kind].push(value);
  }
}

function read(element) {
  if (element.id) note("ids", String(element.id));
  for (const name of element.classList ?? []) note("classes", name);
}

/** `isNew` tells that this document has just started, even without any element. */
function send(isNew = false) {
  waiting = null;
  if (!isNew && !fresh.classes.length && !fresh.ids.length) return;
  const message = { address: location.href, document: DOCUMENT, isNew, ...fresh };
  fresh = { classes: [], ids: [] };
  // Fails when the filters are being replaced.
  chrome.runtime.sendMessage(message).catch(() => {});
}

function later() {
  waiting ??= setTimeout(() => send(), 150);
}

const observer = new MutationObserver((changes) => {
  for (const change of changes) {
    if (change.type === "attributes") read(change.target);
    for (const node of change.addedNodes) {
      if (node.nodeType !== Node.ELEMENT_NODE) continue;
      read(node);
      for (const child of node.querySelectorAll("[id], [class]")) read(child);
    }
  }
  if (fresh.classes.length || fresh.ids.length) later();
});

send(true);
observer.observe(document, {
  subtree: true,
  childList: true,
  attributes: true,
  attributeFilter: ["class", "id"],
});
