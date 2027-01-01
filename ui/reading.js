// Easy reading: the words and the pictures of an article, drawn by Brume. Nothing of the page runs here.

import { send, setting, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { button, host } from "./parts.js";

const SIZES = ["small", "normal", "large"];
const TONES = ["light", "sepia", "dark"];

const leave = () => send("run", { action: "read" });

function link(address, text) {
  const open = (event) => {
    const isAside = event.ctrlKey || event.button === 1;
    send("navigate", { input: address, newTab: isAside, background: isAside });
  };
  return h(
    "span",
    {
      role: "link",
      tabindex: "0",
      title: address,
      onclick: open,
      onauxclick: (event) => event.button === 1 && open(event),
      onkeydown: (event) => event.key === "Enter" && open(event),
    },
    text,
  );
}

function run({ text, link: address, isBold, isSlanted }) {
  let part = address ? link(address, text) : text;
  if (isBold) part = h("strong", {}, part);
  if (isSlanted) part = h("em", {}, part);
  return part;
}

const TAGS = { title: "h2", subtitle: "h3", text: "p", quote: "blockquote", code: "pre", caption: "p", item: "li" };

function block(one, number) {
  const { kind, place, runs, width, height, isHere } = one;
  if (kind !== "picture") return h(TAGS[kind], { key: place, class: `is-${kind}` }, runs.map(run));
  const vars = { "--ratio": `${width} / ${height}`, "--width": `${width}px` };
  const image = isHere && h("img", { src: `/articles/${number}/${place}`, alt: runs[0]?.text ?? "" });
  return h("div", { key: place, class: "reading-picture", vars }, image);
}

/** The items that follow one another are one list. */
function lists(blocks, number) {
  const parts = [];
  let list = null;
  for (const one of blocks) {
    if (one.kind !== "item") {
      list = null;
      parts.push(block(one, number));
      continue;
    }
    if (!list || (one.number === 1 && list.props.start)) {
      const start = one.number && String(one.number);
      list = { tag: start ? "ol" : "ul", props: { key: `list-${one.place}`, start }, items: [] };
      parts.push(list);
    }
    list.items.push(block(one, number));
  }
  return parts.map((part) => (part.items ? h(part.tag, part.props, part.items) : part));
}

function shownTone() {
  const { readerTone } = state.settings;
  if (readerTone !== "auto") return readerTone;
  return matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function tools(tone) {
  const size = SIZES.indexOf(state.settings.readerSize);
  return h(
    "div",
    { class: "reading-tools", role: "toolbar", "aria-label": t("reading.tools") },
    h("span", { class: "is-small", "aria-hidden": "true" }, "A"),
    h("input", {
      type: "range",
      id: "reading-size",
      min: "0",
      max: String(SIZES.length - 1),
      step: "1",
      value: String(size),
      "aria-label": t("reading.size"),
      "aria-valuetext": t(`reading.${SIZES[size]}`),
      vars: { "--part": String(size / (SIZES.length - 1)) },
      oninput: (event) => setting("readerSize", SIZES[Number(event.target.value)]),
    }),
    h("span", { class: "is-large", "aria-hidden": "true" }, "A"),
    h(
      "div",
      { class: "reading-tones", role: "radiogroup", "aria-label": t("reading.tone") },
      TONES.map((name) =>
        h("button", {
          type: "button",
          role: "radio",
          key: name,
          class: `is-${name}`,
          title: t(`reading.${name}`),
          "aria-label": t(`reading.${name}`),
          "aria-checked": String(name === tone),
          onclick: () => setting("readerTone", name),
        }),
      ),
    ),
    button(t("reading.close"), leave, { id: "reading-close" }),
  );
}

export function readingPage() {
  const { number, article } = state.reading;
  const { title, author, site, language, isRightToLeft, minutes, blocks } = article;
  const tone = shownTone();
  const from = [site || host(state.page.url), author, t("reading.minutes", { count: minutes })];
  return h(
    "div",
    { class: `reading is-${tone} is-${state.settings.readerSize}`, key: "reading" },
    h(
      "div",
      {
        class: "reading-page",
        tabindex: "-1",
        autofocus: true,
        onkeydown: (event) => event.key === "Escape" && leave(),
      },
      h(
        "article",
        { lang: language || null, dir: isRightToLeft ? "rtl" : null },
        h("p", { class: "reading-from" }, from.filter(Boolean).join(", ")),
        h("h1", {}, title),
        lists(blocks, number),
      ),
    ),
    tools(tone),
  );
}
