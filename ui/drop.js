// A link dropped on the tabs opens, and one dropped on the bar of the bookmarks stays there. Outside the fields, nothing
// else that is dropped on the interface does anything.

import { send } from "./bridge.js";
import { dropOnBar, holdsFavourite, markBar } from "./favourites.js";
import { giveExtension } from "./settings/extensions.js";

const LINK = "text/uri-list";
let place = null;

function mark(next) {
  place?.classList.remove("takes-link");
  place = next;
  place?.classList.add("takes-link");
}

const isInField = ({ target }) => target.matches?.("input, textarea");
const isLink = (event) => event.dataTransfer.types.includes(LINK);

function barUnder(event) {
  const isTaken = isLink(event) || holdsFavourite(event);
  return isTaken ? event.target.closest?.(".favourites-bar") : null;
}

function over(event) {
  if (isInField(event)) return mark(null);
  const bar = barUnder(event);
  markBar(bar && event);
  const isFile = event.dataTransfer.types.includes("Files") && event.target.closest?.(".extensions-page");
  const tabs = isLink(event) ? event.target.closest?.(".sidebar, .tabs, .new-tab") : null;
  if (tabs !== place) mark(tabs);
  event.preventDefault();
  event.dataTransfer.dropEffect = bar && holdsFavourite(event) ? "move" : isFile ? "copy" : bar || tabs ? "link" : "none";
}

export function watchDrops() {
  document.addEventListener("dragenter", over);
  document.addEventListener("dragover", over);
  document.addEventListener("dragleave", (event) => {
    if (event.relatedTarget) return;
    mark(null);
    markBar(null);
  });
  document.addEventListener("drop", (event) => {
    if (isInField(event)) return;
    event.preventDefault();
    if (event.target.closest?.(".extensions-page")) return giveExtension(event.dataTransfer.files[0]);
    const address = event.dataTransfer.getData(LINK).split(/\r?\n/).find((line) => line && !line.startsWith("#"));
    markBar(null);
    if (barUnder(event)) return dropOnBar(event, address);
    if (!place) return;
    mark(null);
    const text = event.dataTransfer.getData("text/plain");
    if (address) send("drop-link", { address, text: text === address ? "" : text.slice(0, 300) });
  });
}
