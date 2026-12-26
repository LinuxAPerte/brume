// Notice shown when the window goes full screen. The page is under it: it cannot cover it.

import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";

let last = 0;

export function fullscreenNotice() {
  const { notice } = state.window;
  if (!notice) return null;
  const { id, byPage, site, isShown } = notice;
  const text = site ? t("fullscreen.site", { site }) : t(byPage ? "fullscreen.page" : "fullscreen.user");
  return h("p", { class: `fullscreen-notice ${isShown ? "is-shown" : ""}`, role: "status", key: `fullscreen-${id}` }, text);
}

/** The browser puts the interface above the page once its bars are hidden, then the notice appears. */
export function reportNotice() {
  const id = state.window.notice?.id;
  if (!id || id === last) return;
  last = id;
  // The second frame starts after the first one is painted.
  requestAnimationFrame(() => requestAnimationFrame(() => send("notice-ready", { id })));
}
