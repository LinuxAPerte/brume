// A site asks for a password. The browser hands it to the engine: it is not kept here.

import { send, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { popover } from "./panels.js";
import { button, icon } from "./parts.js";
import { mayTakeKeyboard } from "./writing.js";

function field(name, props) {
  const id = `sign-in-${name}`;
  return h(
    "div",
    { class: "form-field", key: name },
    h("label", { for: id }, t(`sign-in.${name}`)),
    h("input", { id, name, class: "input", autocomplete: "off", spellcheck: "false", ...props }),
  );
}

export function signInPrompt({ id, origin, isExposed, refused }) {
  const answer = (credentials) => send("answer-sign-in", { id, credentials });
  const cancel = () => answer(null);
  const title = t("sign-in.title", { site: origin });
  const onsubmit = (event) => {
    event.preventDefault();
    const { user, password } = event.target.elements;
    if (user.value || password.value) answer({ user: user.value, password: password.value });
    else user.focus();
  };
  return popover(
    {
      anchor: null,
      label: title,
      class: "prompt is-centred",
      key: `sign-in-${id}`,
      onclose: cancel,
      // Nothing typed is lost.
      onoutside: () => {},
      ofPage: true,
    },
    h(
      "form",
      { onsubmit },
      h("h2", {}, title),
      refused && h("p", { class: "sign-in-refused", role: "alert" }, t("sign-in.refused")),
      isExposed && h("div", { class: "state-line" }, icon("lock-simple-open"), h("p", {}, t("sign-in.insecure"))),
      field("user", {
        type: "text",
        autofocus: mayTakeKeyboard(),
        // The question goes away with its tab and comes back.
        initial: view.signInName?.id === id ? view.signInName.text : "",
        oninput: (event) => (view.signInName = { id, text: event.target.value }),
      }),
      field("password", { type: "password" }),
      h(
        "div",
        { class: "form-actions" },
        button(t("cancel"), cancel, { key: "cancel" }),
        button(t("sign-in.accept"), null, { type: "submit", class: "button is-primary", key: "accept" }),
      ),
    ),
  );
}
