// Main menu, and the menus opened by a right click.

import { ACTIONS, keys, label } from "./actions.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { isLinux, percent, t } from "./i18n.js";
import { isSimple, zoom } from "./look.js";
import { copy, icon, iconButton } from "./parts.js";
import { backdrop, closePanel, openPanel } from "./panels.js";
import { open } from "./suggest.js";

export const LINE = "line";

/** Arrow keys, first letters and Escape. */
function onkeydown(close) {
  return (event) => {
    const own = event.currentTarget;
    const items = [...own.querySelectorAll("button:not(:disabled)")].filter((one) => one.closest("[role=menu]") === own);
    const current = items.indexOf(document.activeElement);
    const moves = { ArrowDown: current + 1, ArrowUp: current - 1, Home: 0, End: -1 };
    if (event.key in moves) items.at(moves[event.key] % items.length)?.focus();
    else if (event.key === "Escape" || event.key === "Tab") close();
    else if (event.key.length === 1 && event.key !== " " && !event.ctrlKey) {
      const starts = (item) => item.textContent.toLowerCase().startsWith(event.key.toLowerCase());
      const next = [...items.slice(current + 1), ...items.slice(0, current + 1)].find(starts);
      next?.focus();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };
}

/** Time to reach the other lines when the mouse goes there straight, over the next line. */
const CORNER = 300;
/** Between a line and the ones that it opens. */
const GAP = 14;
const NARROWEST = 230;
let leaving = null;

/** Where the other lines of `line` have room: at its right, at its left, or under it in a small window. */
function placeOf(line, count) {
  const { left, right, top } = line.getBoundingClientRect();
  const [before, after] = [left - GAP, innerWidth - right - GAP];
  const side = after >= NARROWEST || after >= before ? "is-after" : "is-before";
  const lowest = innerHeight - 8 - Math.min(count * 38 + GAP, innerHeight * 0.6);
  return { side: Math.max(before, after) < NARROWEST ? "is-under" : side, up: Math.max(0, top - lowest) };
}

/** A line that opens other ones next to it. */
function branch({ label: text, icon: symbol, items }, close) {
  const isOpen = view.branch?.name === text && view.branch.panel === view.panel;
  const show = (event) => {
    clearTimeout(leaving);
    const line = event.currentTarget.closest(".menu-branch");
    if (!isOpen) change({ branch: { name: text, panel: view.panel, ...placeOf(line, items.filter(Boolean).length) } });
  };
  const hide = () => change({ branch: null });
  const leave = () => {
    clearTimeout(leaving);
    leaving = setTimeout(hide, CORNER);
  };
  return h(
    "div",
    { class: "menu-branch", key: text, onpointerenter: show, onpointerleave: leave },
    h(
      "button",
      {
        type: "button",
        role: "menuitem",
        class: "menu-item",
        "aria-haspopup": "menu",
        "aria-expanded": isOpen,
        onclick: show,
        onkeydown: (event) => {
          if (event.key !== "ArrowRight") return;
          event.stopPropagation();
          show(event);
          const line = event.currentTarget.parentElement;
          setTimeout(() => line.querySelector("[role=menu] button")?.focus());
        },
      },
      icon(symbol),
      h("span", {}, text),
      icon("caret-right"),
    ),
    isOpen &&
      h(
        "div",
        {
          class: `menu is-branch ${view.branch.side}`,
          vars: { "--up": `${view.branch.up}px` },
          role: "menu",
          "aria-label": text,
          onkeydown: (event) => {
            if (event.key !== "ArrowLeft") return onkeydown(close)(event);
            event.stopPropagation();
            event.currentTarget.parentElement.querySelector("button").focus();
            hide();
          },
        },
        lines(items, close),
      ),
  );
}

export function item({ id, label: text, icon: symbol, colour, keys: shortcut, isDisabled, run }, close) {
  return h(
    "button",
    {
      type: "button",
      role: "menuitem",
      class: "menu-item",
      disabled: Boolean(isDisabled),
      key: id ?? text,
      onclick: (event) => {
        close();
        run(event);
      },
    },
    symbol ? icon(symbol) : h("span", { class: "menu-colour", "data-colour": colour }),
    h("span", {}, text),
    shortcut && h("kbd", {}, shortcut),
  );
}

/** Lines only separate: none at the ends, never two in a row. */
function lines(items, close) {
  const shown = items
    .filter(Boolean)
    .filter((entry, index, all) => entry !== LINE || (index > 0 && all[index - 1] !== LINE));
  if (shown.at(-1) === LINE) shown.pop();
  return shown.map((entry, index) => {
    if (entry === LINE) return h("hr", { key: `line-${index}` });
    if (entry.items) return branch(entry, close);
    return entry.tag ? entry : item(entry, close);
  });
}

/** Menu at a position of the window. Stays inside it. */
export function menu(name, { x, y, isEnd = false }, close, items) {
  const height = document.documentElement.clientHeight;
  return [
    backdrop(close, { key: "menu-backdrop" }),
    h(
      "div",
      {
        class: `menu ${isEnd ? "is-end" : ""} ${y > height * 0.6 ? "is-above" : ""}`,
        role: "menu",
        "aria-label": t("menu.title"),
        tabindex: "-1",
        autofocus: true,
        key: `${name}-${x}-${y}`,
        vars: { "--x": `${x}px`, "--y": `${y}px` },
        onkeydown: onkeydown(close),
        oncontextmenu: (event) => event.preventDefault(),
      },
      lines(items, close),
    ),
  ];
}

function zoomRow() {
  const isPage = state.page?.kind === "page";
  const run = (action) => () => send("run", { action });
  const props = { disabled: !isPage };
  return h(
    "div",
    { class: "menu-row", key: "zoom" },
    icon("magnifying-glass-plus"),
    h("span", {}, t("zoom.title")),
    iconButton("minus", t("zoom.out"), run("zoom-out"), props),
    h(
      "button",
      { type: "button", class: "zoom-level", title: t("zoom.reset"), onclick: run("zoom-reset"), ...props },
      percent(isPage ? state.page.zoom : 100),
    ),
    iconButton("plus", t("zoom.in"), run("zoom-in"), props),
  );
}

export function mainMenu() {
  const button = document.getElementById("menu-button");
  const action = (name) => {
    const { icon: symbol, keys: shortcut, when, run } = ACTIONS.find((known) => known.name === name);
    return { label: label(name), icon: symbol, keys: keys(shortcut), isDisabled: !when(), run };
  };
  const palette = {
    label: t("palette.title"),
    icon: "list-magnifying-glass",
    keys: "Ctrl K",
    run: () => openPanel("palette"),
  };
  const overview = { label: t("overview.title"), icon: "grid", run: () => openPanel("overview") };
  return menu("main", { x: button.getBoundingClientRect().right, y: button.closest(".toolbar").getBoundingClientRect().bottom, isEnd: true }, closePanel, [
    action("new-tab"),
    action("reopen-tab"),
    palette,
    overview,
    LINE,
    zoomRow(),
    action("fullscreen"),
    action("find"),
    action("bubble"),
    action("capture"),
    action("print"),
    LINE,
    action("bookmark"),
    action("downloads"),
    action("settings"),
  ]);
}

/** Field of the interface that has the menu, with what is selected in it. */
let edited = null;

export function rememberField(field) {
  edited = { field, start: field.selectionStart, end: field.selectionEnd };
}

/** The commands of the engine act on the control in use. */
function returnToField() {
  const { field, start, end } = edited;
  field.focus();
  // The fields for numbers do not tell their selection.
  if (start !== null) field.setSelectionRange(start, end);
}

/** Commands of the engine shown in the menu of a page, with their icon. */
const COMMANDS = {
  link: { saveLinkAs: "download-simple" },
  image: { copyImage: "copy", copyImageLocation: "link", saveImageAs: "download-simple" },
  media: { saveMediaAs: "download-simple", copyLinkToMedia: "link", pictureInPicture: "picture-in-picture" },
  edit: { undo: "arrow-u-up-left", redo: "arrow-u-up-right", cut: "scissors", copy: "copy", paste: "clipboard", selectAll: "selection-all" },
  text: { copy: "copy" },
  page: { saveAs: "download-simple", print: "printer" },
  wholePage: { back: "arrow-left", forward: "arrow-right", reload: "arrow-clockwise", saveAs: "download-simple", print: "printer" },
};

function commands(group) {
  return Object.entries(COMMANDS[group]).map(([name, symbol]) => {
    const known = state.menu.items.find((command) => command.name === name);
    return (
      known && {
        label: t(`command.${name}`),
        icon: symbol,
        isDisabled: !known.enabled,
        run: () => send("menu", { command: known.command }),
      }
    );
  });
}

/** What Windows proposes in place of the word underlined in red. */
function corrections() {
  const words = state.menu.items.filter(({ name }) => name === "spellcheck");
  return words.map(({ label: word, command }) => ({
    label: word,
    icon: "pencil-simple",
    run: () => send("menu", { command }),
  }));
}

/** What the simple style shows first, with an icon above each name. */
function quickRow(close) {
  const { canGoBack, canGoForward, bookmark } = state.page;
  const line = (action, symbol, isDisabled) =>
    item({ label: t(`quick.${action}`), icon: symbol, isDisabled, run: () => send("run", { action }) }, close);
  return h(
    "div",
    { class: "menu-quick", role: "group", key: "quick" },
    line("back", "arrow-left", !canGoBack),
    line("forward", "arrow-right", !canGoForward),
    line("reload", "arrow-clockwise"),
    line("bookmark", bookmark ? "star-fill" : "star"),
  );
}

export function pageMenu() {
  const { target, cleanLink, opensLink, opensImage, inPage } = state.menu;
  const { link, image, selection, editable } = target;
  let isChosen = false;
  const close = () => {
    if (!inPage) returnToField();
    // A command of the engine closes the menu itself.
    queueMicrotask(() => isChosen || send("menu", { command: null }));
  };
  const ofEngine = (entries) =>
    entries.map(
      (entry) =>
        entry && {
          ...entry,
          run: () => {
            isChosen = true;
            entry.run();
          },
        },
    );
  const engine = (group) => ofEngine(commands(group));
  // The engine of Linux tells that there is a selection, and not its words: they are then empty.
  const isSelected = typeof selection === "string";
  const isPlain = !link && !image && !isSelected && !editable;
  const words = selection?.trim() ?? "";
  const short = words.length > 24 ? `${words.slice(0, 24).trim()}…` : words;
  const hasQuickRow = isSimple() && inPage && !editable && state.page.site;
  return menu("page", { x: target.x / zoom(), y: target.y / zoom() }, close, [
    hasQuickRow && quickRow(close),
    ...ofEngine(corrections()),
    LINE,
    ...(link
      ? [
          opensLink && { label: t("menu.open-link"), icon: "plus", run: () => openFromMenu(false, false) },
          opensLink && { label: t("menu.open-link-behind"), icon: "page-behind", run: () => openFromMenu(false, true) },
          opensLink && isLinux() && { label: t("action.bubble"), icon: "bubble", run: () => send("bubble-from-menu") },
          { label: t("menu.copy-link"), icon: "link", run: () => copy(cleanLink ?? link) },
          ...engine("link"),
          LINE,
        ]
      : []),
    ...(image
      ? [
          opensImage && { label: t("menu.open-image"), icon: "image", run: () => openFromMenu(true, false) },
          ...engine("image"),
          LINE,
        ]
      : []),
    ...engine("media"),
    LINE,
    ...(editable ? engine("edit") : isSelected ? engine("text") : []),
    ...(words
      ? [
          {
            label: t("menu.search", { text: short }),
            icon: "magnifying-glass",
            run: () => send("search", { text: words }),
          },
          LINE,
        ]
      : []),
    ...(isPlain ? engine(hasQuickRow ? "page" : "wholePage") : []),
  ]);
}

function openFromMenu(image, background) {
  send("open-from-menu", { image, background });
}

export function bookmarkMenu() {
  const { x, y, bookmark: id } = view.panel;
  const bookmark = state.bookmarks.find((known) => known.id === id);
  if (!bookmark) return null;
  const neighbours = state.bookmarks.filter((known) => known.folder === bookmark.folder);
  const rank = neighbours.indexOf(bookmark);
  const move = (offset) => () =>
    send("move-bookmark", { id, index: state.bookmarks.indexOf(neighbours[rank + offset]) });
  return menu("bookmark", { x, y }, closePanel, [
    { label: t("menu.open-link"), icon: "plus", run: () => open(bookmark.url, { altKey: true }) },
    LINE,
    { label: t("bookmark.up"), icon: "caret-up", isDisabled: rank === 0, run: move(-1) },
    {
      label: t("bookmark.down"),
      icon: "caret-down",
      isDisabled: rank === neighbours.length - 1,
      run: move(1),
    },
    { label: t("bookmark.edit"), icon: "pencil-simple", run: () => openPanel("bookmark", { bookmark: id }) },
    { label: t("bookmark.remove"), icon: "trash", run: () => send("remove-bookmark", { id }) },
  ]);
}
