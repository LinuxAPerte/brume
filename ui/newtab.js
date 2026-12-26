// New tab page: search and bookmarks.

import { coast, emblem, stroke } from "./art.js";
import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { isSimple } from "./look.js";
import { searchField } from "./address.js";
import { bookmarkIcon, button, folders, host, iconButton } from "./parts.js";
import { openPanel } from "./panels.js";
import { openSection } from "./settings.js";
import { groupLabel } from "./simple/column.js";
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
    bookmarkIcon(bookmark),
    h("span", { class: "bookmark-title" }, bookmark.title),
    detail,
  );
}

function bookmarkRow(bookmark) {
  return h(
    "li",
    { class: "bookmark", key: bookmark.id },
    bookmarkLink(bookmark, h("span", { class: "bookmark-host" }, host(bookmark.url).replace(/^www\./, ""))),
    iconButton("dots-three", t("bookmark.menu", { title: bookmark.title }), (event) => {
      const box = event.currentTarget.getBoundingClientRect();
      openMenu(bookmark, box.left, box.bottom + 4);
    }),
  );
}

function bookmarkList() {
  if (!state.bookmarks.length) {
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
  const groups = [...folders()].filter(([, items]) => items.length);
  return h(
    "div",
    { class: "bookmark-groups", key: "bookmarks" },
    groups.map(([folder, items]) =>
      h(
        "section",
        { key: folder, "aria-label": folder || t("bookmark.list") },
        (folder || groups.length > 1) && h("h2", {}, folder || t("bookmark.list")),
        h("ul", {}, items.map(bookmarkRow)),
      ),
    ),
  );
}

/** The bookmarks as tiles, for the simple style. */
function favourites() {
  if (!state.bookmarks.length) return bookmarkList();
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
            { type: "button", onclick: () => send("group", { action: "resume", index }) },
            h("span", { class: "kept-titles" }, group.titles.map((title, rank) => h("span", { key: rank }, title))),
            h("span", {}, groupLabel(group), t("group.count", { count: group.count })),
          ),
        ),
      ),
    ),
  );
}

/** The image that the user chose, instead of the hills. */
function backdropImage() {
  const { backdrop } = state.settings;
  if (!isSimple() || backdrop === null) return null;
  return h("img", { class: "new-tab-image", src: `new-tab/${backdrop}`, alt: "", key: `image-${backdrop}` });
}

export function newTabPage() {
  return h(
    "div",
    { class: "new-tab-page", key: "new-tab-page" },
    backdropImage() ?? coast(),
    h(
      "div",
      { class: "new-tab-content" },
      isSimple()
        ? h("img", { class: "new-tab-logo", src: "art/logo.png", alt: "Brume", key: "logo" })
        : h(
            "div",
            { class: "welcome", key: "welcome" },
            stroke("idle"),
            h("div", {}, h("h1", {}, "Brume"), h("p", {}, t("tab.welcome"))),
          ),
      searchField(),
      isSimple() ? [favourites(), keptGroups()] : bookmarkList(),
    ),
  );
}
