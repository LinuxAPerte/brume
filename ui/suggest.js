// Search among the tabs, the bookmarks and the actions, shared by the address bar and the palette.

import { availableActions } from "./actions.js";
import { send, state, view } from "./bridge.js";
import { groupName } from "./column.js";
import { h } from "./dom.js";
import { bookmarkIcon, icon, shortAddress, tabIcon } from "./parts.js";
import { date, isToday, t, time } from "./i18n.js";

/** Lower case and without accents. */
export const plain = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const bareAddress = (address) => shortAddress(address).replace(/^(http:\/\/)?(www\.)?/, "");

/** 0 when a word is missing. Beginnings of words count more. */
function score(words, title, detail = "") {
  const [name, rest] = [plain(title), plain(detail)];
  let total = 0;
  for (const word of words) {
    if (name.startsWith(word)) total += 4;
    else if (name.includes(` ${word}`)) total += 3;
    else if (rest.replace(/^www\./, "").startsWith(word)) total += 3;
    else if (name.includes(word)) total += 2;
    else if (rest.includes(word)) total += 1;
    else return 0;
  }
  return total;
}

function best(items, query, limit) {
  const words = plain(query).split(/\s+/).filter(Boolean);
  if (!words.length) return items.slice(0, limit);
  return items
    .map((item) => ({ item, points: score(words, item.title, item.address ?? item.detail) }))
    .filter(({ points }) => points > 0)
    .sort((a, b) => b.points - a.points)
    .slice(0, limit)
    .map(({ item }) => item);
}

/** Opens an address as asked by the keys held: a new tab with Alt, in the background with Ctrl. */
export function open(address, event) {
  const background = Boolean(event?.ctrlKey);
  send("navigate", { input: address, newTab: Boolean(event?.altKey) || background, background });
}

/** Each result has a `key`, an `icon`, a `title`, an optional `detail`, the `address` that it hides, and `run(event)`. */
export function tabs(query, limit) {
  const items = state.tabs.list
    .filter((tab) => tab.id !== state.tabs.active && tab.kind !== "new-tab")
    .map((tab) => ({
      key: `tab-${tab.id}`,
      icon: tabIcon(tab),
      title: tab.kind === "settings" ? t("settings.title") : tab.title || shortAddress(tab.url),
      detail: tab.kind === "settings" ? "" : bareAddress(tab.url),
      tab,
      hint: t("suggest.tab"),
      run: () => send("select-tab", { id: tab.id }),
    }));
  return best(items, query, limit);
}

/** Closed since Brume was opened: nothing about them is written on the disk. */
export function closedTabs(query, limit) {
  const items = state.tabs.closedToday.map((tab) => ({
    key: `closed-${tab.id}`,
    icon: bookmarkIcon(tab),
    title: tab.title || shortAddress(tab.url),
    detail: t(isToday(tab.closed) ? "tab.closed-at" : "tab.closed-on", { time: isToday(tab.closed) ? time(tab.closed) : date(tab.closed / 1000) }),
    address: bareAddress(tab.url),
    run: () => send("group", { action: "reopen", id: tab.id }),
  }));
  return best(items, query, limit);
}

export function bookmarks(query, limit) {
  const items = state.bookmarks.map((bookmark) => ({
    key: `bookmark-${bookmark.id}`,
    icon: bookmarkIcon(bookmark),
    title: bookmark.title,
    detail: bareAddress(bookmark.url),
    hint: t("suggest.bookmark"),
    run: (event) => open(bookmark.url, event),
  }));
  return best(items, query, limit);
}

/** The groups of tabs: the chosen one opens, and shows its first tab. */
export function tabGroups(query, limit) {
  const items = state.tabs.groups.map((group) => {
    const tabs = state.tabs.list.filter((tab) => tab.group === group.id);
    return {
      key: `group-${group.id}`,
      icon: h("span", { class: "menu-colour", "data-colour": group.colour }),
      title: groupName(group),
      detail: t("group.count", { count: tabs.length }),
      run: () => {
        send("group", { action: "fold", id: group.id, folded: false });
        if (!tabs.some((tab) => tab.id === state.tabs.active)) send("select-tab", { id: tabs[0].id });
      },
    };
  });
  return best(items, query, limit);
}

/** Pages imported from another browser, that the browser has just found for this text. */
export function history(query, limit) {
  const known = new Set([...state.bookmarks, ...state.tabs.list].map((item) => item.url));
  const items = (view.history ?? [])
    .filter((page) => !known.has(page.url))
    .map((page) => ({
      key: `history-${page.url}`,
      icon: icon("clock"),
      title: page.title || shortAddress(page.url),
      detail: bareAddress(page.url),
      hint: t("suggest.history"),
      run: (event) => open(page.url, event),
    }));
  return best(items, query, limit);
}

export function actions(query, limit) {
  const items = availableActions().map((action) => ({
    key: `action-${action.name}`,
    icon: icon(action.icon),
    title: action.label,
    hint: action.keys,
    run: action.run,
  }));
  return best(items, query, limit);
}

/**
 * What the text itself means: `address` is given by the browser, or missing for a search. A text that
 * holds a password is refused.
 */
export function typed(text, { address, isRefused }) {
  const { searchName } = state.settings;
  const meaning = isRefused ? "refused" : address ? "open" : "search";
  return {
    key: "typed",
    icon: icon({ refused: "warning", open: "globe", search: "magnifying-glass" }[meaning]),
    title: address ? shortAddress(address) : text,
    detail: meaning === "search" && searchName !== "DuckDuckGo" ? t("suggest.search-with", { engine: searchName }) : t(`suggest.${meaning}`),
    run: (event) => open(text, event),
  };
}
