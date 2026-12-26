// Saved passwords: the list in the settings, and the panel that fills a page.

import { emblem } from "./art.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { isLinux, t } from "./i18n.js";
import { passwordsFile } from "./importing.js";
import { button, icon, iconButton } from "./parts.js";
import { closePanel, popover } from "./panels.js";

const ROWS = 100;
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

function loginRow(login) {
  const { id } = login;
  const isRevealed = view.revealed?.id === id;
  const remove = (event) => {
    // A double click on the bin, which was at this place, does not count as an answer.
    if (event.detail > 1) return;
    change({ removing: null });
    send("vault", { action: "remove", id });
  };
  return h(
    "li",
    { key: id },
    h("span", {}, site(login)),
    h("span", { class: "answer" }, name(login)),
    isRevealed && h("output", { class: "revealed" }, view.revealed.text),
    view.removing === id
      ? [
          button(t("cancel"), () => change({ removing: null }), { class: "button is-small", key: "cancel" }),
          button(t("vault.remove"), remove, { class: "button is-small is-danger", key: "remove" }),
        ]
      : [
          iconButton(
            isRevealed ? "eye-slash" : "eye",
            t(isRevealed ? "vault.hide" : "vault.show"),
            isRevealed ? hidePassword : () => reveal(login),
            { key: "eye" },
          ),
          iconButton("trash", t("vault.remove"), () => change({ removing: id }), { key: "trash" }),
        ],
  );
}

export function vaultSection() {
  if (isLinux()) {
    return h("div", { class: "vault-empty" }, emblem("cle"), h("p", {}, t("vault.unavailable")));
  }
  const { logins, hasFailed, wasDamaged } = state.vault;
  if (hasFailed) return h("p", { class: "import-error", role: "alert" }, t("vault.failed"));
  const { filter = "", shown = ROWS } = view.vault ?? {};
  const words = filter.trim().toLowerCase();
  const matching = logins.filter((login) => `${site(login)} ${login.username}`.toLowerCase().includes(words));
  return [
    wasDamaged && h("p", { class: "import-error", role: "alert", key: "damaged" }, t("vault.damaged")),
    logins.length === 0 &&
      h("div", { class: "vault-empty", key: "empty" }, emblem("cle"), h("p", {}, t("vault.empty"))),
    logins.length > 0 && h("p", { class: "vault-help", key: "help" }, t("vault.detail")),
    logins.length > 8 &&
      h("input", {
        class: "input vault-filter",
        type: "text",
        spellcheck: "false",
        placeholder: t("vault.filter"),
        "aria-label": t("vault.filter"),
        value: filter,
        oninput: (event) => change({ vault: { filter: event.target.value } }),
        key: "filter",
      }),
    logins.length > 0 &&
      h(
        "div",
        { class: "site-list logins-list", key: "logins" },
        h("ul", {}, matching.slice(0, shown).map(loginRow)),
        matching.length > shown &&
          button(t("import.more", { count: Math.min(ROWS, matching.length - shown) }), () => change({ vault: { filter, shown: shown + ROWS } }), {
            class: "button is-small",
          }),
      ),
    passwordsFile(),
  ];
}
