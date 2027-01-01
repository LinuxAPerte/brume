// The extensions in the bar: their button, their list, and the card around the small window of one of them.

import { extensionIcon } from "./adding.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { zoom } from "./look.js";
import { closePanel, openPanel, popover, togglePanel } from "./panels.js";
import { iconButton } from "./parts.js";
import { openSection } from "./settings.js";

export const known = (id) => state.extensions.find((one) => one.id === id);

export const mayOpen = ({ isOn, isBroken, popup }) => isOn && !isBroken && Boolean(popup);

function open(extension) {
  // Its button can do its work without any window: the list would stay over the page.
  if (view.panel?.name === "extensions") closePanel();
  if (mayOpen(extension)) send("open-extension", { id: extension.id });
  else if (extension.isOn && !extension.isBroken && extension.options) options(extension);
  else openSection("extensions");
}

export function options({ id }) {
  closePanel();
  send("open-extension-options", { id });
}

function openMenu(event, { id }) {
  event.preventDefault();
  const box = event.currentTarget.getBoundingClientRect();
  openPanel("extension-menu", { id, x: event.clientX || box.left, y: event.clientY || box.bottom });
}

/** Nothing before the first extension. */
export function extensionButtons() {
  if (!state.extensions.length) return null;
  const pinned = state.extensions.filter((one) => one.isPinned && mayOpen(one));
  return [
    ...pinned.map((one) =>
      h(
        "button",
        {
          type: "button",
          id: `extension-${one.id}`,
          class: "icon-button extension-button",
          title: one.name,
          "aria-label": one.name,
          "aria-expanded": view.panel?.name === "extension" && state.extension.window?.id === one.id,
          key: one.id,
          onclick: () => open(one),
          oncontextmenu: (event) => openMenu(event, one),
        },
        extensionIcon(one),
      ),
    ),
    iconButton("puzzle-piece", t("settings.extensions"), () => togglePanel("extensions"), {
      id: "extensions-button",
      "aria-expanded": view.panel?.name === "extensions",
      key: "extensions",
    }),
  ];
}

export function extensionsPanel() {
  const row = (one) =>
    h(
      "li",
      { key: one.id, class: mayOpen(one) || one.options ? "" : "is-off" },
      h(
        "button",
        { type: "button", class: "menu-item", onclick: () => open(one), oncontextmenu: (event) => openMenu(event, one) },
        extensionIcon(one),
        h("span", {}, one.name),
        (!one.isOn || one.isSilent) && h("small", {}, t(one.isOn ? "extensions.silent-short" : "extensions.off")),
      ),
      mayOpen(one) &&
        iconButton("pin", t(one.isPinned ? "extensions.unpin" : "extensions.pin"), () => pin(one), {
          "aria-pressed": String(one.isPinned),
          class: one.isPinned ? "is-on" : "",
        }),
    );
  const manage = () => {
    closePanel();
    openSection("extensions");
  };
  return popover(
    { anchor: "extensions-button", label: t("settings.extensions"), class: "extensions-panel" },
    h("h2", {}, t("settings.extensions")),
    h("ul", { key: "list" }, state.extensions.map(row)),
    h("button", { type: "button", class: "button", onclick: manage, key: "manage" }, t("extensions.manage")),
  );
}

export const pin = ({ id, isPinned }) => send("pin-extension", { id, isPinned: !isPinned });

/** Before its page says the size that it wants. */
const FIRST_SIZE = { width: 320, height: 120 };

export function extensionWindow() {
  const { window } = state.extension;
  if (!window) return null;
  const one = known(window.id);
  const { width, height } = window.size ?? FIRST_SIZE;
  const anchor = document.getElementById(`extension-${window.id}`) ? `extension-${window.id}` : "extensions-button";
  return popover(
    {
      anchor,
      label: one?.name ?? t("settings.extensions"),
      class: "extension-window",
      vars: { "--width": `${width / zoom()}px`, "--height": `${height / zoom()}px` },
    },
    h("div", {
      id: "extension-page",
      class: window.size ? "" : "is-waiting",
      key: "page",
    }),
  );
}

let shown = { panel: null, place: "", list: null };

/** Once everything is drawn: the page of the extension goes in its card, and what is no longer shown ends. */
export function followExtension() {
  const panel = view.panel?.name ?? null;
  if (shown.panel === "add-extension" && panel !== "add-extension" && state.extension.adding) send("forget-extension");
  // Its card is still in the document while it fades.
  const page = panel === "extension" && state.extension.window?.size && document.getElementById("extension-page");
  if (page) {
    const { left, top, width, height } = page.getBoundingClientRect();
    const place = { left: left * zoom(), top: top * zoom(), width: width * zoom(), height: height * zoom() };
    if (JSON.stringify(place) !== shown.place) send("place-extension", { place });
    shown.place = JSON.stringify(place);
  } else if (shown.panel === "extension" && panel !== "extension") {
    if (state.extension.window) send("place-extension", { place: null });
    shown.place = "";
  }
  shown.panel = panel;
  const list = [".extensions-panel", ".extension-line"].find((place) => document.querySelector(place));
  if (list && list !== shown.list) send("ask-extensions");
  shown.list = list;
}

/** The program ended what the panel was about. */
export function forgetExtension() {
  const { adding, window } = state.extension;
  const isOver = { "add-extension": !adding, extension: !window }[view.panel?.name];
  if (isOver) change({ panel: null });
}
