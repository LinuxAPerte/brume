// What Brume looks like: its style, its colour, its glass, and a small Brume that shows the result in cells.

import { send, setting, state } from "../bridge.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { isSimple } from "../look.js";
import { button, icon, toggle } from "../parts.js";
import { reveal } from "../reveal.js";
import { column } from "../column.js";
import { tabStrip, toolbar } from "../toolbar.js";
import { choice, group, heading, line } from "./rows.js";

const ACCENTS = {
  brume: "#1f3df0",
  sky: "#0b7fd6",
  teal: "#00857f",
  green: "#1b8a3f",
  yellow: "#f2b705",
  orange: "#f2701d",
  pink: "#e0357f",
  violet: "#7a3ff2",
  grey: "#5c6370",
};

const BUTTONS = {
  overview: "grid",
  downloads: "download-simple",
  bookmarks: "star",
  reopen: "reopen",
  mullvad: "tunnel",
};

/** Real pictures of Brume, by day or by night: see `portraits/sites.rs` in the tests. */
function picture(name) {
  return h(
    "picture",
    {},
    h("source", { srcset: `art/look/${name}-dark.webp`, media: "(prefers-color-scheme: dark)" }),
    h("img", { src: `art/look/${name}-light.webp`, alt: "" }),
  );
}

/** Under the heading of the same name. */
export function pictureChoice(id, names, current, onchange, pictureName = (name) => name) {
  return h(
    "div",
    { class: "pictures", role: "radiogroup", "aria-labelledby": `section-${id}`, key: id },
    names.map((name) =>
      h(
        "label",
        { class: `picture-choice ${name === current ? "is-chosen" : ""}`, key: name },
        picture(pictureName(name)),
        h(
          "span",
          {},
          t(`${id}.${name}`),
          h("input", { type: "radio", name: id, checked: name === current, onchange: () => onchange(name) }),
        ),
      ),
    ),
  );
}

function accents() {
  const current = state.settings.accent.toLowerCase();
  const known = Object.keys(ACCENTS).find((name) => ACCENTS[name] === current);
  return h(
    "section",
    { class: "accents", key: "accents" },
    h(
      "div",
      { role: "radiogroup", "aria-labelledby": "section-accent" },
      Object.entries(ACCENTS).map(([name, colour]) =>
        h("input", {
          type: "radio",
          name: "accent",
          checked: colour === current,
          title: t(`accent.${name}`),
          "aria-label": t(`accent.${name}`),
          vars: { "--colour": colour },
          key: name,
          onchange: () => setting("accent", colour),
        }),
      ),
      h("input", {
        type: "color",
        class: known ? "" : "is-chosen",
        title: t("accent.own"),
        "aria-label": t("accent.own"),
        value: current,
        vars: { "--colour": current },
        onchange: (event) => setting("accent", event.target.value),
        key: "own",
      }),
    ),
    h("p", {}, known ? t(`accent.${known}`) : current),
  );
}

/** On a picture with colours, because the bars themselves have little behind them. */
function glassChoice() {
  const { glass } = state.settings;
  const show = (event) => {
    event.target.style.setProperty("--part", event.target.value / 100);
    document.documentElement.style.setProperty("--tinted", event.target.value / 100);
  };
  return h(
    "section",
    { class: "glass-choice", key: "glass" },
    h(
      "div",
      { class: "glass-scene", "aria-hidden": "true" },
      h("span", {}, icon("arrow-left"), icon("arrow-right")),
      h("span", {}, icon("lock-simple"), "cotesauvage.example"),
      h("span", {}, icon("star"), icon("dots-three")),
    ),
    h(
      "div",
      { class: "glass-slide" },
      h("span", {}, t("glass.clear")),
      h("input", {
        type: "range",
        id: "glass",
        min: "0",
        max: "100",
        step: "10",
        value: String(glass),
        "aria-labelledby": "section-glass",
        "aria-describedby": "glass-detail",
        vars: { "--part": String(glass / 100) },
        oninput: show,
        onchange: (event) => setting("glass", Number(event.target.value)),
      }),
      h("span", {}, t("glass.tinted")),
    ),
    h("p", { id: "glass-detail" }, t("settings.glass-detail")),
  );
}

const row = (id, title, value, values, onchange, props) => line(id, t(title), choice(id, value, values, onchange), props);

export const themeRow = () =>
  row("theme", "settings.theme", state.settings.theme, ["light", "dark", "system"], (value) => reveal("theme", value), {
    symbol: "contrast",
  });

const cellRows = () => [
  row("cells", "settings.cells", state.settings.cellSize, ["fine", "normal", "large"], (value) => setting("cellSize", value), {
    symbol: "grid-3x3",
  }),
  row("letters", "settings.letters", state.settings.letters, ["readable", "cells"], (value) => setting("letters", value), {
    symbol: "text-start-a",
  }),
  row("site-icons", "settings.site-icons", state.settings.siteIcons, ["cells", "original"], (value) => setting("siteIcons", value), {
    symbol: "image",
  }),
];

function barButtonRow([name, symbol]) {
  const id = `bar-${name}`;
  const isShown = state.settings.barButtons.includes(name);
  const control = toggle(id, isShown, (value) => setting("barButton", { button: name, shown: value }));
  return line(id, t(`bar-button.${name}`), control, { symbol });
}

/** The bars themselves, smaller, around a page that is only drawn. Nothing in it answers. */
function preview() {
  const isTop = state.settings.tabLayout === "horizontal";
  return h(
    "figure",
    { class: "live", key: "live" },
    h(
      "div",
      { class: "live-window", inert: true, "aria-hidden": "true" },
      h(
        "div",
        { class: `frame ${isTop ? "is-horizontal" : "is-vertical"}` },
        !isTop && toolbar(true),
        isTop ? tabStrip() : column(),
        h(
          "div",
          { class: "column" },
          isTop && toolbar(false),
          h("div", { class: "live-page" }, h("i"), h("b"), [1, 2, 3, 4, 5, 6].map((key) => h("span", { key }))),
        ),
      ),
    ),
    h("figcaption", {}, icon("eye"), t("settings.live")),
  );
}

/** Brume copies the image: the file of the user can move. */
function backdropRow() {
  const { backdrop } = state.settings;
  const describe = { "aria-describedby": "backdrop-label" };
  const buttons = h(
    "div",
    { class: "row-buttons" },
    button(t("backdrop.choose"), () => send("choose-backdrop"), describe),
    backdrop !== null && button(t("backdrop.remove"), () => send("remove-backdrop"), describe),
  );
  return line("backdrop", t("settings.backdrop"), buttons, { symbol: "image", detail: t("settings.backdrop-detail") });
}

export function lookPage() {
  return h(
    "div",
    { class: "look-page", key: "look" },
    h(
      "div",
      {},
      h("section", { class: "rows", key: "theme" }, themeRow(), backdropRow()),
      heading("style"),
      pictureChoice("style", ["simple", "cells"], state.settings.style, (style) => reveal("style", style)),
      heading("accent"),
      accents(),
      isSimple() ? [heading("glass"), glassChoice()] : group("in-cells", cellRows()),
      group("bar-buttons", Object.entries(BUTTONS).map(barButtonRow)),
    ),
    // The window itself shows the other style better than a small one at the end of the page.
    !isSimple() && h("div", {}, preview()),
  );
}
