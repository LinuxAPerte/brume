// The saved passwords on one page of the simple style: the list, and what is known of the one that is chosen.

import { emblem } from "../art.js";
import { change, send, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, t } from "../i18n.js";
import { bookmarkIcon, button, copy, icon, iconButton, siteIcon } from "../parts.js";
import { openSection } from "../settings.js";
import { open } from "../suggest.js";
import { hidePassword, name, reveal, site } from "../vault.js";
import { always } from "./privacy.js";

const ROWS = 100;

const set = (changes) => change({ vault: { ...view.vault, ...changes } });

function loginIcon(login) {
  const known = state.bookmarks.find((bookmark) => bookmark.icon && bookmark.url.startsWith(`${login.origin}/`));
  return known ? bookmarkIcon(known) : siteIcon(null, site(login));
}

function fact(label, value, ...controls) {
  return h("div", { class: "fact", key: label }, h("span", {}, label), h("div", {}, value), controls);
}

function details(login) {
  const { id, origin, username } = login;
  const isRevealed = view.revealed?.id === id;
  const isRemoving = view.removing === id;
  const remove = (event) => {
    // A double click on the button that was at this place does not count as an answer.
    if (event.detail > 1) return;
    change({ removing: null });
    send("vault", { action: "remove", id });
  };
  return h(
    "section",
    { class: "login-card", key: id, "aria-label": site(login) },
    h(
      "header",
      {},
      loginIcon(login),
      h("div", {}, h("h2", {}, site(login)), h("p", {}, origin)),
      button([icon("open"), t("vault.visit")], (event) => open(origin, { altKey: true, ctrlKey: event.ctrlKey })),
    ),
    fact(
      t("vault.username"),
      name(login),
      username && iconButton("copy", t("vault.copy-username"), () => copy(username)),
    ),
    fact(
      t("vault.password"),
      h("output", { class: isRevealed ? "revealed" : "hidden-password" }, isRevealed ? view.revealed.text : "•".repeat(12)),
      iconButton(isRevealed ? "eye-slash" : "eye", t(isRevealed ? "vault.hide" : "vault.show"), isRevealed ? hidePassword : () => reveal(login)),
    ),
    fact(t("vault.filling"), t("vault.filling-detail")),
    h(
      "footer",
      {},
      isRemoving
        ? [
            button(t("cancel"), () => change({ removing: null }), { key: "cancel" }),
            button(t("vault.remove"), remove, { class: "button is-danger", key: "remove" }),
          ]
        : [
            button([icon("pencil-simple"), t("vault.edit")], () => set({ form: { site: site(login), username } }), { key: "edit" }),
            button([icon("trash"), t("vault.remove")], () => change({ removing: id }), { class: "button is-dangerous", key: "trash" }),
          ],
    ),
  );
}

function form({ site: address, username }) {
  const isKnown = Boolean(address);
  const field = (id, label, props) =>
    h("label", { key: id }, h("span", {}, label), h("input", { class: "input", name: id, required: true, spellcheck: "false", autocomplete: "off", ...props }));
  return h(
    "form",
    {
      class: "login-card",
      key: `form-${address ?? ""}-${username ?? ""}`,
      onsubmit: (event) => {
        event.preventDefault();
        const data = Object.fromEntries(new FormData(event.currentTarget));
        event.currentTarget.reset();
        send("vault", { action: "keep", ...data });
        set({ form: null });
      },
    },
    h("h2", {}, t(isKnown ? "vault.edit-title" : "vault.add-title")),
    field("site", t("vault.site"), { initial: address ?? "", readonly: isKnown || null, autofocus: !isKnown, placeholder: t("sites.placeholder") }),
    field("username", t("vault.username"), { initial: username ?? "", readonly: isKnown || null, required: false }),
    field("password", t("vault.password"), { type: "password", autofocus: isKnown }),
    h(
      "footer",
      {},
      button(t("cancel"), () => set({ form: null })),
      h("button", { type: "submit", class: "button is-primary" }, t("save")),
    ),
  );
}

export function passwordButtons() {
  if (isLinux() || state.vault.hasFailed) return null;
  return [
    button([icon("import"), t("settings.moving")], () => openSection("moving"), { key: "import" }),
    button([icon("plus"), t("vault.add")], () => set({ form: {} }), { class: "button is-primary", key: "add" }),
  ];
}

export function passwordsPage() {
  if (isLinux()) return h("section", { class: "rows vault-empty" }, emblem("cle"), h("p", {}, t("vault.unavailable")));
  const { logins, hasFailed, wasDamaged } = state.vault;
  if (hasFailed) return h("p", { class: "import-error", role: "alert" }, t("vault.failed"));
  const { filter = "", shown = ROWS, chosen, form: wanted } = view.vault ?? {};
  const words = filter.trim().toLowerCase();
  const matching = logins.filter((login) => `${site(login)} ${login.username}`.toLowerCase().includes(words));
  const current = logins.find((login) => login.id === chosen) ?? matching[0];
  return [
    wasDamaged && h("p", { class: "import-error", role: "alert", key: "damaged" }, t("vault.damaged")),
    h(
      "div",
      { class: "logins-page", key: "logins" },
      logins.length > 0 &&
        h(
          "section",
          { class: "logins-side", "aria-label": t("vault.title"), key: "side" },
          h(
            "label",
            { class: "small-search" },
            icon("magnifying-glass"),
            h("input", {
              type: "text",
              class: "field-text",
              spellcheck: "false",
              placeholder: t("vault.search", { count: logins.length }),
              "aria-label": t("vault.filter"),
              value: filter,
              oninput: (event) => set({ filter: event.target.value }),
            }),
          ),
          h(
            "ul",
            {},
            matching.slice(0, shown).map((login) =>
              h(
                "li",
                { key: login.id },
                h(
                  "button",
                  {
                    type: "button",
                    "aria-current": login === current && !wanted ? "true" : null,
                    onclick: () => {
                      hidePassword();
                      set({ chosen: login.id, form: null });
                    },
                  },
                  loginIcon(login),
                  h("span", {}, h("b", {}, site(login)), h("small", {}, name(login))),
                  icon("caret-right"),
                ),
              ),
            ),
          ),
          matching.length > shown &&
            button(t("import.more", { count: Math.min(ROWS, matching.length - shown) }), () => set({ shown: shown + ROWS })),
        ),
      h(
        "div",
        { class: "login-side", key: "one" },
        wanted ? form(wanted) : current ? details(current) : h("section", { class: "login-card vault-empty", key: "empty" }, emblem("cle"), h("p", {}, t("vault.empty"))),
        h(
          "section",
          { class: "login-guard", key: "guard" },
          icon("color-keys"),
          h("div", {}, h("b", {}, t("vault.hello")), h("p", {}, t("vault.hello-detail"))),
          always(),
        ),
      ),
    ),
  ];
}
