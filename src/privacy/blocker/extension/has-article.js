"use strict";

/** Runs in the page. An article has several real paragraphs, in the same place, and not only links. */
function hasArticle() {
  const lengths = new Map();
  for (const paragraph of document.querySelectorAll("p, pre")) {
    const { length } = paragraph.textContent.trim();
    if (length < 80 || paragraph.checkVisibility?.() === false || paragraph.closest("li, footer, aside, nav, form, dialog")) continue;
    const place = paragraph.parentElement.parentElement ?? paragraph.parentElement;
    lengths.set(place, (lengths.get(place) ?? 0) + length);
  }
  return Math.max(0, ...lengths.values()) > 900;
}
