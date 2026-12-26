// Form to add or change a bookmark.

import { send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { button, folders } from "./parts.js";
import { closePanel, popover } from "./panels.js";

function textField(name, label, value, props = {}) {
  const id = `bookmark-${name}`;
  return h(
    "div",
    { class: "form-field", key: name },
    h("label", { for: id }, label),
    h("input", { id, name, type: "text", class: "input", initial: value, spellcheck: "false", ...props }),
  );
}

export function bookmarkPanel() {
  const { page } = state;
  const id = view.panel.bookmark ?? page?.bookmark;
  const known = state.bookmarks.find((bookmark) => bookmark.id === id);
  if (!known && page?.kind !== "page") return null;
  const initial = known ?? { title: page.title || page.url, url: page.url, folder: "" };
  const names = [...folders().keys()].filter(Boolean);
  const save = (event) => {
    event.preventDefault();
    const data = Object.fromEntries(new FormData(event.target));
    send(known ? "edit-bookmark" : "add-bookmark", { ...data, ...(known && { id: known.id }) });
    closePanel();
  };
  const form = h(
    "form",
    { onsubmit: save, key: `form-${id ?? page.url}` },
    h("h2", {}, t(known ? "bookmark.edit" : "bookmark.add")),
    textField("title", t("bookmark.title"), initial.title, { required: true, autofocus: true }),
    textField("url", t("bookmark.url"), initial.url, { required: true }),
    textField("folder", t("bookmark.folder"), initial.folder, {
      list: "bookmark-folders",
      placeholder: t("bookmark.no-folder"),
    }),
    h("datalist", { id: "bookmark-folders" }, names.map((name) => h("option", { value: name, key: name }))),
    h(
      "div",
      { class: "form-actions" },
      known &&
        button(
          t("bookmark.remove"),
          () => {
            send("remove-bookmark", { id: known.id });
            closePanel();
          },
          { class: "button is-small", key: "remove" },
        ),
      h("span", { class: "spacer" }),
      button(t("cancel"), closePanel, { key: "cancel" }),
      h("button", { type: "submit", class: "button is-primary", key: "save" }, t("save")),
    ),
  );
  // Without a visible star, the form is shown in the middle.
  const isAnchored = view.panel.bookmark == null;
  return popover(
    {
      anchor: isAnchored ? "bookmark-button" : null,
      label: t(known ? "bookmark.edit" : "bookmark.add"),
      class: `bookmark-panel ${isAnchored ? "" : "is-centred"}`,
      autofocus: false,
    },
    form,
  );
}
