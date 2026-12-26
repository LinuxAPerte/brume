// Saved passwords: the panel that fills a page, and the password that is shown.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { t } from "./i18n.js";
import { button, icon } from "./parts.js";
import { closePanel, popover } from "./panels.js";

/** A password does not stay on the screen. */
const SHOWN_FOR = 30_000;

let timer = null;

export const site = (login) => login.origin.replace("https://", "");
export const name = (login) => login.username || t("vault.no-name");

export function hidePassword() {
  clearTimeout(timer);
  if (view.revealed) change({ revealed: null });
}

/** Windows has recognised the user. */
export function showPassword({ id, text }) {
  clearTimeout(timer);
  timer = setTimeout(hidePassword, SHOWN_FOR);
  change({ revealed: { id, text } });
}

/** The logins of exactly this page. The browser checks again before it writes anything. */
export function loginsHere() {
  const { page } = state;
  if (page?.kind !== "page" || page.problem) return [];
  const origin = URL.parse(page.url)?.origin;
  return state.vault.logins.filter((login) => login.origin === origin);
}

export function loginsPanel() {
  const logins = loginsHere();
  const fill = (id) => {
    closePanel();
    send("vault", { action: "fill", id });
  };
  return popover(
    { anchor: "logins-button", label: t("vault.title"), class: "logins-panel" },
    h("h2", {}, t("vault.title")),
    h("p", {}, t("vault.fill-detail")),
    h(
      "div",
      { class: "logins" },
      logins.map((login) =>
        givingButton([icon("key"), name(login)], `${login.id} ${login.origin}`, () => fill(login.id), {
          class: "menu-item",
          key: login.id,
        }),
      ),
    ),
  );
}

/** Windows asks who is there first. */
export const reveal = (login) =>
  send("vault", { action: "reveal", id: login.id, reason: t("vault.reason", { name: name(login), site: site(login) }) });
