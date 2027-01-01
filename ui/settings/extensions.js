// The settings of the extensions: one line for each, and the field that adds one.

import { extensionIcon, rightsList, storeOf } from "../adding.js";
import { change, send, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { button, icon, toggle } from "../parts.js";
import { switchRow } from "./rows.js";

function line(one) {
  const { id, name, version, isOn, isBroken, isSilent, rights } = one;
  const problem = isBroken ? "extensions.broken" : isOn && isSilent && "extensions.silent";
  const isOpen = view.extension === id;
  const detail = [isOn ? null : t("extensions.off"), storeOf(one), t("extensions.version", { version })];
  return h(
    "div",
    { class: "extension-line", key: id },
    extensionIcon(one),
    h(
      "div",
      { class: "option-text" },
      h("span", { id: `extension-${id}-name` }, name),
      h("p", { class: problem ? "is-warning" : "" }, problem ? t(problem) : detail.filter(Boolean).join(", ")),
    ),
    toggle(`extension-${id}-switch`, isOn, (value) => send("turn-extension", { id, isOn: value }), {
      "aria-label": t("extensions.on", { name }),
    }),
    h(
      "div",
      { class: "extension-actions", key: "actions" },
      rights &&
        button(t("extensions.rights"), () => change({ extension: isOpen ? null : id }), {
          class: "button is-small",
          "aria-expanded": String(isOpen),
        }),
      isOn &&
        !isBroken &&
        one.options &&
        button(t("extensions.options"), () => send("open-extension-options", { id }), { class: "button is-small" }),
      button(t("extensions.remove"), () => send("remove-extension", { id }), { class: "button is-small" }),
    ),
    state.settings.asksStores &&
      one.waiting &&
      h(
        "p",
        { class: "extension-waiting", key: "waiting" },
        h("span", {}, t("extensions.waiting")),
        button(t("extensions.look"), () => send("show-extension-update", { id }), { class: "button is-small" }),
      ),
    isOpen && rightsList(one),
  );
}

export async function giveExtension(file) {
  if (file) send("add-extension-file", { file: new Uint8Array(await file.arrayBuffer()).toBase64() });
}

function adding() {
  const { asksStores } = state.settings;
  const submit = (event) => {
    event.preventDefault();
    const field = event.target.elements.link;
    if (field.value.trim()) send("add-extension", { link: field.value });
    field.value = "";
  };
  return h(
    "form",
    { class: "extension-form", key: "add", onsubmit: submit },
    h("label", { for: asksStores ? "extension-link" : "extension-file" }, t(`extensions.add-${asksStores ? "link" : "file"}`)),
    h("p", {}, t(`extensions.add-${asksStores ? "link" : "file"}-detail`)),
    asksStores && h(
      "div",
      { class: "field-row", key: "link" },
      h("input", {
        id: "extension-link",
        name: "link",
        class: "input",
        type: "text",
        spellcheck: "false",
        autocomplete: "off",
        placeholder: "https://chromewebstore.google.com/detail/…",
      }),
      h("button", { type: "submit", class: "button is-primary" }, t("extensions.accept")),
    ),
    h("input", {
      type: "file",
      id: "extension-file",
      accept: ".crx,.zip",
      hidden: true,
      onchange: ({ target }) => {
        giveExtension(target.files[0]);
        target.value = "";
      },
    }),
    button(t("extensions.file"), () => document.getElementById("extension-file").click(), { class: "button is-small", key: "file" }),
  );
}

const empty = () =>
  h(
    "div",
    { class: "extensions-empty", key: "empty" },
    icon("puzzle-piece"),
    h("h2", {}, t("extensions.empty")),
    h("p", {}, t(state.settings.asksStores ? "extensions.empty-detail" : "extensions.empty-file-detail")),
  );

/** At the end of an import: those of the other browser. */
export function extensionsOffer(extensions) {
  const isHere = ({ link }) => state.extensions.some(({ id }) => link.endsWith(id));
  return h(
    "div",
    { class: "import-extensions", key: "extensions" },
    h("h3", {}, t("extensions.offered")),
    h(
      "ul",
      { class: "rows" },
      extensions.map((one) =>
        h(
          "li",
          { key: one.link },
          h("span", {}, one.name),
          isHere(one)
            ? h("small", {}, t("extensions.known"))
            : button(t("extensions.accept"), () => send("add-extension", { link: one.link }), {
                class: "button is-small",
                "aria-label": t("extensions.accept-one", { name: one.name }),
              }),
        ),
      ),
    ),
  );
}

export function extensionsPage() {
  const { extensions } = state;
  return h(
    "div",
    { class: "extensions-page", key: "extensions" },
    extensions.length ? h("section", { class: "rows", key: "list" }, extensions.map(line)) : empty(),
    h("section", { class: "rows", key: "form" }, adding()),
    extensions.length > 0 &&
      state.settings.asksStores &&
      h(
        "section",
        { class: "rows", key: "updates" },
        switchRow("extension-updates", t("extensions.updates"), "extensionUpdates", {
          symbol: "arrow-clockwise",
          detail: t("extensions.updates-detail"),
        }),
      ),
  );
}
