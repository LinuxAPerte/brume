// The bar of the bookmarks: under the address, always or on the new tab only.

import { change, send, state, view } from "./bridge.js";
import { groupLabel } from "./column.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { LINE, menu } from "./menus.js";
import { bookmarkLink, showsBar } from "./newtab.js";
import { closePanel, openPanel, popover } from "./panels.js";
import { bookmarkIcon, button, icon } from "./parts.js";
import { open } from "./suggest.js";

/** More would not fit in the widest window. */
const MOST = 80;
/** Opening more pages than this at once asks first. */
const MANY = 10;

/** How many entries have room: the others are in the menu at the end. */
let room = MOST;

/** In the order of the list: each bookmark out of the folders, and each folder where its first one is. */
export function entries() {
  const found = new Map();
  for (const bookmark of state.bookmarks) {
    const [folder] = bookmark.folder.split("/");
    const key = folder ? `folder-${folder}` : `link-${bookmark.id}`;
    if (!found.has(key)) found.set(key, { key, folder, items: [] });
    found.get(key).items.push(bookmark);
  }
  return [...found.values()];
}

const itemsOf = (folder) => entries().find((entry) => entry.folder === folder)?.items ?? [];

function openBehind(items) {
  for (const { url } of items) open(url, { ctrlKey: true });
}

function openAll(folder) {
  const items = itemsOf(folder);
  if (items.length > MANY) openPanel("open-folder", { folder });
  else openBehind(items);
}

export function openFolderPanel() {
  const { folder } = view.panel;
  const items = itemsOf(folder);
  const label = t("favourites.many", { count: items.length });
  const accept = () => {
    closePanel();
    openBehind(items);
  };
  return popover(
    { label, class: "is-centred open-folder" },
    h("h2", {}, label),
    h("p", {}, t("favourites.many-detail")),
    h(
      "div",
      { class: "form-actions" },
      h("span", { class: "spacer" }),
      button(t("cancel"), closePanel),
      button(t("favourites.open"), accept, { class: "button is-primary" }),
    ),
  );
}

function line(bookmark) {
  return h(
    "button",
    {
      type: "button",
      role: "menuitem",
      class: "menu-item",
      title: bookmark.url,
      key: bookmark.id,
      onclick: (event) => {
        closePanel();
        open(bookmark.url, event);
      },
      onauxclick: (event) => event.button === 1 && open(bookmark.url, { ctrlKey: true }),
      oncontextmenu: ({ clientX, clientY, currentTarget }) => {
        const box = currentTarget.getBoundingClientRect();
        openPanel("bookmark-menu", { bookmark: bookmark.id, x: clientX || box.left, y: clientY || box.bottom });
      },
    },
    bookmarkIcon(bookmark, 16),
    h("span", {}, bookmark.title),
  );
}

/** What a folder holds, with the name of each folder inside it above its own. */
function folderLines(folder, items) {
  const inside = new Map();
  for (const bookmark of items) {
    const path = bookmark.folder.slice(folder.length + 1);
    inside.set(path, [...(inside.get(path) ?? []), bookmark]);
  }
  const sorted = [...inside].sort(([one], [other]) => Boolean(one) - Boolean(other));
  return [
    ...sorted.flatMap(([path, held]) => [path && h("p", { class: "menu-heading", key: path }, path), ...held.map(line)]),
    LINE,
    { label: t("favourites.all"), icon: "page-behind", run: () => openAll(folder) },
  ];
}

export function folderMenu() {
  const { folder, x, y } = view.panel;
  const items = itemsOf(folder);
  return items.length ? menu("bar-folder", { x, y }, closePanel, folderLines(folder, items)) : null;
}

export function restMenu() {
  const { x, y } = view.panel;
  const rest = entries().slice(room);
  const lines = rest.map(({ folder, items }) =>
    folder ? { label: folder, icon: "folder", items: folderLines(folder, items) } : line(items[0]),
  );
  return menu("bar-rest", { x, y, isEnd: true }, closePanel, lines);
}

function folderButton(folder) {
  const show = (event) => {
    const { left, bottom } = event.currentTarget.getBoundingClientRect();
    openPanel("bar-folder", { folder, x: left, y: bottom + 4 });
  };
  return h(
    "button",
    {
      type: "button",
      draggable: "true",
      title: folder,
      "aria-haspopup": "menu",
      "aria-expanded": view.panel?.name === "bar-folder" && view.panel.folder === folder,
      onclick: show,
      onmousedown: (event) => event.button === 1 && event.preventDefault(),
      onauxclick: (event) => event.button === 1 && openAll(folder),
      oncontextmenu: (event) => {
        event.preventDefault();
        show(event);
      },
    },
    icon("folder"),
    h("span", { class: "bookmark-title" }, folder),
  );
}

function keptGroup(group, index) {
  const label = groupLabel(group);
  return h(
    "li",
    { key: `kept-${index}-${label}`, class: "is-group", "data-colour": group.colour },
    h(
      "button",
      { type: "button", title: `${label}\n${t("newtab.resume")}`, onclick: () => send("group", { action: "resume", index }) },
      h("i", { class: "menu-colour" }),
      h("span", { class: "bookmark-title" }, label),
    ),
  );
}

/** One stop for the Tab key: the arrows go from one entry to the next. */
function onkeydown(event) {
  const seen = [...event.currentTarget.querySelectorAll("li:not(.is-over) > *, .bar-rest:not([hidden])")];
  const at = seen.indexOf(document.activeElement);
  const moves = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: -1 };
  if (at < 0 || !(event.key in moves)) return;
  event.preventDefault();
  seen.at(moves[event.key] % seen.length).focus();
}

export function favouritesBar() {
  if (!showsBar()) return null;
  const { bookmarkNames } = state.settings;
  const { kept } = state.tabs;
  const all = entries();
  const showRest = (event) => {
    const { right, bottom } = event.currentTarget.getBoundingClientRect();
    openPanel("bar-rest", { x: right, y: bottom + 4 });
  };
  return h(
    "nav",
    { class: `favourites-bar ${bookmarkNames ? "" : "is-icons"}`, "aria-label": t("newtab.bookmarks"), key: "favourites-bar", onkeydown },
    h(
      "ul",
      {},
      kept.map(keptGroup),
      all.slice(0, MOST).map(({ key, folder, items }, index) =>
        h(
          "li",
          {
            key,
            class: index < room ? "" : "is-over",
            "data-entry": index,
            ondragstart: (event) => hold(event, items, folder),
          },
          folder ? folderButton(folder) : bookmarkLink(items[0]),
        ),
      ),
    ),
    !all.length && !kept.length && h("p", {}, t("favourites.empty")),
    h(
      "button",
      {
        type: "button",
        class: "icon-button bar-rest",
        title: t("favourites.rest"),
        "aria-label": t("favourites.rest"),
        "aria-haspopup": "menu",
        hidden: all.length <= room,
        onclick: showRest,
      },
      icon("dots-three"),
    ),
  );
}

/** Called once it is drawn: what went to a second line has no room. */
export function measureBar() {
  const rows = [...document.querySelectorAll(".favourites-bar [data-entry]")];
  if (!rows.length) return;
  const top = rows[0].parentElement.offsetTop;
  const first = rows.findIndex((row) => row.offsetTop > top + row.offsetHeight / 2);
  const next = first < 0 ? rows.length : first;
  rows.forEach((row, index) => (row.firstElementChild.tabIndex = index ? -1 : 0));
  if (next === room || (first < 0 && room >= rows.length)) return;
  room = first < 0 ? MOST : next;
  change({});
}

const HELD = "application/x-brume-favourites";
/** What the mouse holds. Only its token goes with it: a page could imitate anything else. */
let held = null;
let marked = null;

function hold(event, items, folder) {
  held = { ids: items.map(({ id }) => id), isFolder: Boolean(folder), token: crypto.randomUUID() };
  event.dataTransfer.setData(HELD, held.token);
}

export const holdsFavourite = (event) => event.dataTransfer.types.includes(HELD);

/** Where the mouse is: before an entry, or in a folder. */
function placeAt(event) {
  const rows = [...document.querySelectorAll(".favourites-bar li:not(.is-over)[data-entry]")];
  const row = rows.find((one) => event.clientX < one.getBoundingClientRect().right) ?? rows.at(-1);
  if (!row) return { side: "before", folder: "", before: null };
  const all = entries();
  const index = Number(row.dataset.entry);
  const { left, width } = row.getBoundingClientRect();
  const share = (event.clientX - left) / width;
  const { folder } = all[index];
  const mayEnter = folder && !(holdsFavourite(event) && held?.isFolder);
  if (mayEnter && share > 0.25 && share < 0.75) return { row, side: "into", folder, before: null };
  const isBefore = share < 0.5;
  return { row, side: isBefore ? "before" : "after", folder: "", before: all[isBefore ? index : index + 1]?.items[0].id ?? null };
}

export function markBar(event) {
  delete marked?.dataset.drop;
  marked = null;
  if (!event) return;
  const { row, side } = placeAt(event);
  if (!row) return;
  marked = row;
  row.dataset.drop = side;
}

export function dropOnBar(event, url) {
  const { side, folder, before } = placeAt(event);
  const { dataTransfer } = event;
  if (holdsFavourite(event)) {
    if (dataTransfer.getData(HELD) !== held?.token) return;
    const { ids, isFolder } = held;
    send("bookmark-bar", { action: "place", ids, before, folder: isFolder ? null : side === "into" ? folder : "" });
    held = null;
  } else if (url) {
    const page = new DOMParser().parseFromString(dataTransfer.getData("text/html"), "text/html");
    const title = (page.querySelector("a")?.textContent ?? "").trim().slice(0, 300);
    send("bookmark-bar", { action: "drop", title, url, before, folder });
  }
}
