// The address bar, and the larger field of the new tab page. Both work the same way.

import { addButton } from "./adding.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { percent, t } from "./i18n.js";
import { icon, iconButton } from "./parts.js";
import { openPanel, togglePanel } from "./panels.js";
import { moveInResults, resultList, showCurrent } from "./results.js";
import * as suggest from "./suggest.js";
import { loginsHere } from "./vault.js";

/** `view.typed` holds `{ field, text, address, isRefused, current }` while the user types. */
const typedIn = (field) => (view.typed?.field === field ? view.typed : null);

export function hasSuggestions() {
  return Boolean(view.typed?.text.trim());
}

function results() {
  const { text } = view.typed;
  return [
    suggest.typed(text, view.typed),
    ...suggest.tabs(text, 3),
    ...suggest.bookmarks(text, 5),
    ...suggest.history(text, 4),
  ];
}

export function setHistory({ text, pages }) {
  if (view.typed?.text === text) change({ history: pages });
}

/** The browser says whether a text is an address. */
export function setGuess({ input, address, isRefused }) {
  if (view.typed?.text === input) change({ typed: { ...view.typed, address, isRefused } });
}

export function focusAddress() {
  const isNewTab = state.page?.kind === "new-tab";
  // The bar is not there, and the palette opens addresses too.
  if (state.window.fullscreen && !isNewTab) return openPanel("palette");
  const field = document.getElementById(isNewTab ? "search-field" : "address-field");
  field?.focus();
  field?.select();
}

function field(name, props) {
  const typed = typedIn(name);
  const list = `${name}-results`;
  const isOpen = typed !== null && hasSuggestions();
  const stop = () => change({ typed: null });
  // Another page can take the place of the one on the screen before the first letter. What is typed next still replaces the
  // address: after it, it would go to the site with it.
  const shown = document.getElementById(`${name}-field`);
  if (!typed && shown && shown === document.activeElement && shown.value !== props.value) {
    queueMicrotask(() => shown.select());
  }
  const choose = (current) => {
    change({ typed: { ...view.typed, current } });
    queueMicrotask(() => showCurrent(list));
  };
  const run = (index, event) => {
    const result = results()[index];
    stop();
    document.activeElement.blur();
    result.run(event);
  };
  const input = h("input", {
    id: `${name}-field`,
    class: "field-text",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    role: "combobox",
    "aria-label": t("address.label"),
    "aria-expanded": isOpen,
    "aria-controls": isOpen ? list : null,
    "aria-activedescendant": isOpen ? `${list}-${typed.current}` : null,
    placeholder: t("address.placeholder"),
    value: typed ? typed.text : props.value,
    onfocus: (event) => typedIn(name) || event.target.select(),
    oninput: (event) => {
      const text = event.target.value;
      change({ typed: { field: name, text, address: null, current: 0 } });
      if (!text.trim()) return;
      send("guess", { input: text });
      if (state.import.pages) send("search-history", { text });
    },
    onblur: ({ target }) => {
      // The browser may take the keyboard away for a moment while it moves its surfaces. The menu of
      // the field gives it back, and so does another window.
      const isStillUsed = () =>
        state.menu?.inPage === false ||
        (document.activeElement === target &&
          (document.hasFocus() || (!state.window.focused && hasSuggestions())));
      setTimeout(() => isStillUsed() || !typedIn(name) || stop(), 100);
    },
    onkeydown: (event) => {
      if (isOpen && moveInResults(event, results().length, typed.current, choose, run)) return;
      if (event.key === "Enter" && !event.isComposing && event.target.value.trim()) {
        const text = event.target.value;
        event.target.blur();
        suggest.open(text, event);
      } else if (event.key === "Escape") {
        event.preventDefault();
        if (typed) {
          stop();
          queueMicrotask(() => event.target.select());
        } else {
          event.target.blur();
          send("focus-page");
        }
      }
    },
  });
  const suggestions =
    isOpen && resultList(list, t("address.results"), [{ items: results() }], typed.current, run);
  return { input, suggestions };
}

/** Field of the new tab page. */
export function searchField() {
  const { input, suggestions } = field("search", { value: "" });
  return h(
    "div",
    { class: `search ${suggestions ? "is-open" : ""}`, key: "search" },
    h(
      "div",
      { class: "search-box" },
      icon("magnifying-glass"),
      input,
    ),
    suggestions,
  );
}

const CONNECTIONS = {
  secure: { icon: "lock-simple", label: "site.secure" },
  insecure: { icon: "lock-simple-open", label: "site.insecure" },
  none: { icon: "globe", label: "site.none" },
};

function siteButton(page) {
  const connection = CONNECTIONS[page.connection] ?? { icon: "globe", label: "site.local" };
  const isRisky = page.connection === "insecure";
  const isBroken = page.problem?.error === "certificate";
  return h(
    "button",
    {
      type: "button",
      id: "site-button",
      class: `site-button ${isRisky || isBroken ? "is-risky" : ""}`,
      title: t("site.open"),
      "aria-label": `${t(isBroken ? "site.broken" : connection.label)}. ${t("site.open")}`,
      "aria-expanded": view.panel?.name === "site",
      onclick: () => togglePanel("site"),
    },
    icon(isBroken ? "warning" : connection.icon),
    (isRisky || isBroken) && h("span", {}, t(isBroken ? "site.broken-short" : "site.insecure-short")),
  );
}

/** Address with its site standing out, the last part to be cut. Shown while the field is not used. */
function readableAddress({ url: address, site }) {
  const url = URL.parse(address);
  if (!url?.host) return h("div", { class: "readable", "aria-hidden": "true" }, h("span", { class: "readable-rest" }, address));
  const start = address.indexOf(url.host);
  const end = start + url.host.length;
  const siteStart = url.hostname.endsWith(site) ? start + url.hostname.length - site.length : start;
  const rest = address.slice(end);
  return h(
    "div",
    { class: "readable", "aria-hidden": "true" },
    h("span", { class: "readable-start" }, address.slice(url.protocol === "https:" ? start : 0, siteStart)),
    h("strong", {}, address.slice(siteStart, end)),
    h("span", { class: "readable-rest" }, rest === "/" ? "" : rest),
  );
}

export function addressBar() {
  const { page, settings } = state;
  const isPage = page?.kind === "page";
  const { input, suggestions } = field("address", { value: isPage ? page.url : "" });
  const isTyping = typedIn("address") !== null;
  const isUnblocked = page?.blockerOff || !settings.blocker;
  const whyOff = settings.blocker ? "blocker.off-here" : "blocker.off-everywhere";
  const shield = page && (isUnblocked ? t(whyOff) : t("blocker.count", { count: page.blocked }));
  return h(
    "div",
    { class: `address ${suggestions ? "is-open" : ""}`, id: "address", key: "address" },
    h(
      "div",
      { class: "address-box" },
      isPage ? siteButton(page) : h("span", { class: "site-button is-plain" }, icon("magnifying-glass")),
      h("div", { class: "address-field" }, input, isPage && !isTyping && readableAddress(page)),
      isPage && page.zoom !== 100 &&
        h(
          "button",
          {
            type: "button",
            class: "chip",
            title: t("zoom.reset"),
            key: "zoom",
            onclick: () => send("run", { action: "zoom-reset" }),
          },
          percent(page.zoom),
        ),
      isPage &&
        h(
          "button",
          {
            type: "button",
            class: `chip ${isUnblocked ? "is-off" : ""}`,
            title: shield,
            "aria-label": shield,
            key: "blocked",
            onclick: () => togglePanel("site"),
          },
          icon(isUnblocked ? "shield-slash" : "shield-check"),
          !isUnblocked && page.blocked > 0 && String(page.blocked),
        ),
      loginsHere().length > 0 &&
        iconButton("key", t("vault.open"), () => togglePanel("logins"), {
          id: "logins-button",
          key: "logins",
          "aria-expanded": view.panel?.name === "logins",
        }),
      isPage && page.extension && addButton(),
      isPage &&
        (page.readable || page.reading) &&
        iconButton("book-open", t(page.reading ? "reading.close" : "action.read"), () => send("run", { action: "read" }), {
          id: "reading-button",
          key: "reading",
          class: page.reading ? "is-on" : "",
          "aria-pressed": String(page.reading),
        }),
      isPage &&
        iconButton(
          page.bookmark ? "star-fill" : "star",
          t(page.bookmark ? "action.bookmark-edit" : "action.bookmark"),
          () => togglePanel("bookmark"),
          {
            id: "bookmark-button",
            class: page.bookmark ? "is-on" : "",
            "aria-expanded": view.panel?.name === "bookmark",
          },
        ),
    ),
    suggestions,
  );
}

