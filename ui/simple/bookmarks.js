// The bookmarks under their button, for who wants it in the bar.

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { bookmarkLink } from "../newtab.js";
import { closePanel, popover } from "../panels.js";
import { folders } from "../parts.js";

export function bookmarksPanel() {
  const label = t("newtab.bookmarks");
  const groups = [...folders()].filter(([, items]) => items.length);
  return popover(
    { anchor: "bookmarks-button", label, class: "bookmarks-panel", onclick: (event) => event.target.closest("a") && closePanel() },
    h("h2", {}, label),
    groups.length === 0 && h("p", {}, t("bookmark.empty")),
    groups.map(([folder, items]) =>
      h(
        "section",
        { key: folder },
        folder && h("h3", {}, folder),
        h("ul", {}, items.map((bookmark) => h("li", { key: bookmark.id }, bookmarkLink(bookmark)))),
      ),
    ),
  );
}
