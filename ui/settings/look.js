// What Brume looks like: its style, its colour, the place of its tabs, and a small Brume that shows the result.

import { send, setting, state } from "../bridge.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { isSimple } from "../look.js";
import { button, icon } from "../parts.js";
import { reveal } from "../reveal.js";
import { column } from "../column.js";
import { tabStrip, toolbar } from "../toolbar.js";
import { row } from "./privacy.js";
import { choiceRow, switchRow } from "./rows.js";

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
  reopen: "clock",
  mullvad: "tunnel",
};

const PLACES = ["side", "narrow", "top"];

export function accentName() {
  const { accent } = state.settings;
  const known = Object.keys(ACCENTS).find((name) => ACCENTS[name] === accent.toLowerCase());
  return known ? t(`accent.${known}`) : accent;
}

export function place() {
  const { tabLayout, sidebarCollapsed } = state.settings;
  if (tabLayout === "horizontal") return "top";
  return sidebarCollapsed ? "narrow" : "side";
}

function putTabs(name) {
  setting("tabLayout", name === "top" ? "horizontal" : "vertical");
  if (name !== "top") setting("sidebarCollapsed", name === "narrow");
}

/** Real pictures of Brume, by day or by night: see `the_styles_side_by_side` in the tests. */
function picture(name) {
  return h(
    "picture",
    {},
    h("source", { srcset: `art/look/${name}-dark.webp`, media: "(prefers-color-scheme: dark)" }),
    h("img", { src: `art/look/${name}-light.webp`, alt: "" }),
  );
}

/** Of the tabs in this place, in the present style. */
const placeName = (name) => state.settings.style + (name === "side" ? "" : `-${name}`);

function pictureChoice(id, label, names, current, onchange, pictureName = (name) => name) {
  return h(
    "div",
    { class: "pictures", role: "radiogroup", "aria-label": label, key: id },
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

export const styleChoice = () =>
  pictureChoice("style", t("settings.style"), ["simple", "cells"], state.settings.style, (style) => reveal("style", style));

export const placeChoice = () => pictureChoice("place", t("settings.place"), PLACES, place(), putTabs, placeName);

function accents() {
  const { accent } = state.settings;
  const current = accent.toLowerCase();
  const isOwn = !Object.values(ACCENTS).includes(current);
  return h(
    "section",
    { class: "accents", key: "accents" },
    h("h2", { id: "accent-label" }, t("settings.accent")),
    h("p", {}, accentName()),
    h(
      "div",
      { role: "radiogroup", "aria-labelledby": "accent-label" },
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
        class: isOwn ? "is-chosen" : "",
        title: t("accent.own"),
        "aria-label": t("accent.own"),
        value: current,
        vars: { "--colour": current },
        onchange: (event) => setting("accent", event.target.value),
        key: "own",
      }),
    ),
  );
}

export const themeRow = () =>
  choiceRow("theme", t("settings.theme"), null, state.settings.theme, ["light", "dark", "system"], (value) => reveal("theme", value), {
    row: "contrast",
    light: "sun",
    dark: "moon",
    system: "laptop",
  });

/** They only draw the simple style. */
const fastBarsRow = () =>
  isSimple()
    ? switchRow("fast-bars", t("settings.fast-bars"), t("settings.fast-bars-detail"), "fastBars", "gauge")
    : row("gauge", t("settings.fast-bars"), t("settings.fast-bars-simple"));

const cellRows = () => [
  choiceRow("cells", t("settings.cells"), null, state.settings.cellSize, ["fine", "normal", "large"], (value) => setting("cellSize", value), {
    row: "grid-3x3",
  }),
  choiceRow("letters", t("settings.letters"), null, state.settings.letters, ["readable", "cells"], (value) => setting("letters", value), {
    row: "text-start-a",
  }),
  choiceRow("site-icons", t("settings.site-icons"), null, state.settings.siteIcons, ["cells", "original"], (value) => setting("siteIcons", value), {
    row: "image",
  }),
];

function heightRow() {
  const show = (event) => document.documentElement.style.setProperty("--tab-height", `${event.target.value}px`);
  return h(
    "div",
    { class: "option", key: "height" },
    icon("spacing"),
    h(
      "div",
      { class: "option-text" },
      h("label", { for: "tab-height" }, t("settings.tab-height")),
      h("p", {}, t("settings.tab-height-detail")),
    ),
    h("input", {
      type: "range",
      id: "tab-height",
      min: "28",
      max: "44",
      step: "2",
      value: String(state.settings.tabHeight),
      vars: { "--part": String((state.settings.tabHeight - 28) / 16) },
      oninput: show,
      onchange: (event) => setting("tabHeight", Number(event.target.value)),
    }),
  );
}

function barButtons() {
  const { barButtons: shown } = state.settings;
  return h(
    "section",
    { class: "bar-buttons", key: "buttons" },
    h("h2", {}, t("settings.bar-buttons")),
    h("p", {}, t("settings.bar-buttons-detail")),
    h(
      "div",
      {},
      Object.entries(BUTTONS).map(([name, symbol]) => {
        const isShown = shown.includes(name);
        return h(
          "button",
          {
            type: "button",
            "aria-pressed": isShown,
            key: name,
            onclick: () => setting("barButton", { button: name, shown: !isShown }),
          },
          icon(symbol),
          h("span", {}, t(`bar-button.${name}`)),
        );
      }),
    ),
  );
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
  return row(
    "image",
    t("settings.backdrop"),
    t("settings.backdrop-detail"),
    h(
      "div",
      { class: "row-buttons" },
      button(t("backdrop.choose"), () => send("choose-backdrop")),
      state.settings.backdrop !== null && button(t("backdrop.remove"), () => send("remove-backdrop")),
    ),
  );
}

export function lookPage() {
  return h(
    "div",
    { class: "look-page" },
    h(
      "div",
      {},
      styleChoice(),
      accents(),
      h(
        "section",
        { class: "rows", key: "rows" },
        themeRow(),
        !isSimple() && cellRows(),
        choiceRow("place", t("settings.place"), null, place(), PLACES, putTabs, { row: "sidebar-simple" }),
        heightRow(),
        backdropRow(),
        fastBarsRow(),
      ),
    ),
    h("div", {}, preview(), barButtons()),
  );
}
