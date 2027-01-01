// New tab page: search and bookmarks.

import { emblem, livingCoast } from "./art.js";
import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { searchField } from "./address.js";
import { bookmarkIcon, button, icon } from "./parts.js";
import { openPanel } from "./panels.js";
import { openSection } from "./settings.js";
import { groupLabel } from "./column.js";
import { open } from "./suggest.js";

const openMenu = (bookmark, x, y) => openPanel("bookmark-menu", { bookmark: bookmark.id, x, y });

export function bookmarkLink(bookmark, detail) {
  return h(
    "a",
    {
      href: bookmark.url,
      title: `${bookmark.title}\n${bookmark.url}`,
      onclick: (event) => {
        event.preventDefault();
        open(bookmark.url, event);
      },
      onauxclick: (event) => {
        event.preventDefault();
        if (event.button === 1) open(bookmark.url, { ctrlKey: true });
      },
      oncontextmenu: (event) => {
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        openMenu(bookmark, event.clientX || box.left, event.clientY || box.bottom);
      },
    },
    bookmarkIcon(bookmark, 16),
    h("span", { class: "bookmark-title" }, bookmark.title),
    detail,
  );
}

function noBookmarks() {
  return h(
    "div",
    { class: "no-bookmarks", key: "empty" },
    emblem("signet"),
    h(
      "div",
      {},
      h("p", {}, t("bookmark.empty")),
      button(t("action.moving"), () => openSection("moving")),
    ),
  );
}

/** The bookmarks as tiles. */
function favourites() {
  if (!state.bookmarks.length) return noBookmarks();
  return h(
    "section",
    { class: "favourites", key: "favourites", "aria-label": t("newtab.bookmarks") },
    h("h2", {}, t("newtab.bookmarks")),
    h("ul", {}, state.bookmarks.map((bookmark) => h("li", { key: bookmark.id }, bookmarkLink(bookmark)))),
  );
}

/** The groups of the last time, for who asked to keep them. */
function keptGroups() {
  const { kept } = state.tabs;
  if (!kept.length) return null;
  return h(
    "section",
    { class: "favourites is-kept", key: "kept" },
    h("h2", {}, t("newtab.resume")),
    h(
      "ul",
      {},
      kept.map((group, index) =>
        h(
          "li",
          { key: `${index}-${group.name}` },
          h(
            "button",
            { type: "button", "data-colour": group.colour, onclick: () => send("group", { action: "resume", index }) },
            h(
              "span",
              { class: "kept-titles" },
              group.titles.map((title, rank) => h("span", { key: rank }, h("i", {}, title.trim().charAt(0).toUpperCase()), title)),
            ),
            h("span", {}, groupLabel(group), t("group.count", { count: group.count }), icon("caret-right", "is-cue")),
          ),
        ),
      ),
    ),
  );
}

/** The image that the user chose, instead of the hills. */
function backdropImage() {
  const { backdrop } = state.settings;
  if (backdrop === null) return null;
  return h("img", { class: "new-tab-image", src: `new-tab/${backdrop}`, alt: "", key: `image-${backdrop}` });
}

/** The bar of the bookmarks holds the same, above the page. */
export function showsBar() {
  const { bookmarksBar } = state.settings;
  const isHere = bookmarksBar === "always" || (bookmarksBar === "new-tab" && state.page?.kind === "new-tab");
  return isHere && !state.window.fullscreen;
}

export function newTabPage() {
  const isInBar = showsBar() && state.bookmarks.length > 0;
  return h(
    "div",
    { class: "new-tab-page", key: "new-tab-page" },
    backdropImage() ?? livingCoast(),
    h(
      "div",
      { class: "new-tab-content" },
      h("h1", { class: "new-tab-logo", key: "logo" }, h("img", { src: "art/logo.png", alt: "" }), h("span", {}, "Brume")),
      searchField(),
      !isInBar && favourites(),
      !showsBar() && keptGroups(),
    ),
  );
}
