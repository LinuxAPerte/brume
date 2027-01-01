// Questions of the browser that wait for an answer.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { t } from "./i18n.js";
import { button, icon, shortAddress } from "./parts.js";
import { popover } from "./panels.js";
import { signInPrompt } from "./signin.js";
import { PERMISSIONS } from "./site.js";
import { mayTakeKeyboard } from "./writing.js";

function permissionPrompt({ id, origin, permission }) {
  const isKept = view.rememberAnswer === id;
  const answer = (allow) => () => send("answer-permission", { id, allow, remember: isKept });
  const site = shortAddress(origin);
  return popover(
    {
      anchor: "address",
      align: "start",
      label: t(`ask.${permission}`, { site }),
      class: "prompt",
      ofPage: true,
      onclose: () => send("dismiss-permission", { id }),
    },
    h("div", { class: "state-line" }, icon(PERMISSIONS[permission]), h("p", {}, t(`ask.${permission}`, { site }))),
    h(
      "label",
      { class: "check" },
      h("input", {
        type: "checkbox",
        checked: isKept,
        onchange: (event) => change({ rememberAnswer: event.target.checked ? id : null }),
      }),
      t("ask.remember"),
    ),
    h(
      "div",
      { class: "form-actions" },
      button(t("ask.refuse"), answer(false)),
      givingButton(t("ask.allow"), `${id} ${origin} ${permission}`, answer(true)),
    ),
  );
}

function leavingPrompt({ count, texts, isUnasked }) {
  const answer = (leave) => () => send("answer-leaving", { leave });
  const stay = count > 0 ? t("leaving.stay", { count }) : t(texts > 0 ? "leaving.write" : "leaving.remain");
  return popover(
    { anchor: null, label: t("leaving.title"), class: "prompt is-centred", onclose: answer(false) },
    h("h2", {}, t("leaving.title")),
    isUnasked && h("p", {}, t("leaving.unasked")),
    count > 0 && h("p", {}, t("leaving.text", { count })),
    texts > 0 && h("p", {}, t("leaving.typed", { count: texts })),
    h(
      "div",
      { class: "form-actions" },
      button(t("leaving.leave"), answer(true)),
      button(stay, answer(false), { class: "button is-primary", autofocus: true }),
    ),
  );
}

/** A setting restarts the engine while files are being downloaded. */
function restartingPrompt({ count, mullvadStaysOff }) {
  const answer = (accept) => () => {
    send("answer-restarting", { accept });
    // The fields of the proxy come back to the setting in use.
    if (!accept) change({ refusals: (view.refusals ?? 0) + 1 });
  };
  return popover(
    { anchor: null, label: t("restarting.title", { count }), class: "prompt is-centred", onclose: answer(false) },
    h("h2", {}, t("restarting.title", { count })),
    h("p", {}, t("restarting.text", { count })),
    mullvadStaysOff && h("p", {}, t("restarting.mullvad")),
    h(
      "div",
      { class: "form-actions" },
      button(t("restarting.apply"), answer(true)),
      button(t("leaving.stay", { count }), answer(false), { class: "button is-primary", autofocus: true }),
    ),
  );
}

/** Message of a page: `alert`, `confirm` or `prompt`. */
function pageDialog({ id, dialog, origin, message, text, canSilence }) {
  const title = origin ? t("dialog.from", { site: shortAddress(origin) }) : t("dialog.from-page");
  const form = () => document.getElementById("page-dialog");
  const answer = (accept) => () =>
    send("answer-dialog", {
      id,
      accept,
      text: form()?.elements.text?.value ?? "",
      silence: form()?.elements.silence?.checked ?? false,
    });
  return popover(
    {
      anchor: null,
      label: title,
      class: "prompt is-centred",
      key: `dialog-${id}`,
      ofPage: true,
      onclose: answer(false),
    },
    h(
      "form",
      {
        id: "page-dialog",
        onsubmit: (event) => {
          event.preventDefault();
          answer(true)();
        },
      },
      h("h2", {}, title),
      message && h("p", { class: "page-message" }, message),
      dialog === "prompt" &&
        h("input", {
          type: "text",
          name: "text",
          class: "input",
          initial: text,
          autofocus: mayTakeKeyboard(),
          "aria-label": message || title,
        }),
      canSilence &&
        h("label", { class: "check" }, h("input", { type: "checkbox", name: "silence" }), t("dialog.silence")),
      h(
        "div",
        { class: "form-actions" },
        dialog !== "alert" && button(t("dialog.cancel"), answer(false), { type: "button" }),
        button(t("dialog.accept"), null, {
          type: "submit",
          class: "button is-primary",
          autofocus: dialog !== "prompt" && mayTakeKeyboard(),
        }),
      ),
    ),
  );
}

function leavePagePrompt({ id }) {
  const answer = (accept) => () => send("answer-dialog", { id, accept, text: "", silence: false });
  return popover(
    {
      anchor: null,
      label: t("dialog.leave-title"),
      class: "prompt is-centred",
      key: `dialog-${id}`,
      ofPage: true,
      onclose: answer(false),
    },
    h("h2", {}, t("dialog.leave-title")),
    h("p", {}, t("dialog.leave-text")),
    h(
      "div",
      { class: "form-actions" },
      button(t("dialog.leave"), answer(true)),
      button(t("dialog.stay"), answer(false), { class: "button is-primary", autofocus: mayTakeKeyboard() }),
    ),
  );
}

/** The page to show again is the answer to a form: a payment would leave twice. */
function resendPrompt({ id, origin }) {
  const answer = (accept) => () => send("answer-dialog", { id, accept, text: "", silence: false });
  return popover(
    {
      anchor: null,
      label: t("dialog.resend-title"),
      class: "prompt is-centred",
      key: `dialog-${id}`,
      ofPage: true,
      onclose: answer(false),
    },
    h("h2", {}, t("dialog.resend-title")),
    h("p", {}, t("dialog.resend-text", { site: shortAddress(origin ?? "") })),
    h(
      "div",
      { class: "form-actions" },
      button(t("dialog.cancel"), answer(false), { autofocus: mayTakeKeyboard() }),
      givingButton(t("dialog.resend"), `resend ${id}`, answer(true)),
    ),
  );
}

/** A link of the page belongs to another application, such as `mailto:`. */
function outsidePrompt({ id, origin, application, address, withoutProxy }) {
  const answer = (accept) => () => send("answer-outside", { id, accept });
  const title = application ? t("outside.title", { application }) : t("outside.title-any");
  return popover(
    { anchor: null, label: title, class: "prompt is-centred", ofPage: true, onclose: answer(false) },
    h("h2", {}, title),
    h("p", {}, origin ? t("outside.from", { site: shortAddress(origin) }) : t("outside.from-page")),
    h("p", { class: "page-message outside-address" }, address),
    withoutProxy && h("p", {}, t("outside.proxy")),
    h(
      "div",
      { class: "form-actions" },
      button(t("dialog.cancel"), answer(false), { autofocus: mayTakeKeyboard() }),
      givingButton(t("outside.open"), `${id} ${origin} ${application} ${address}`, answer(true)),
    ),
  );
}

export function prompt() {
  const { question } = state;
  if (question.kind === "leaving") return leavingPrompt(question);
  if (question.kind === "restarting") return restartingPrompt(question);
  if (question.kind === "permission") return permissionPrompt(question);
  if (question.kind === "outside") return outsidePrompt(question);
  if (question.kind === "sign-in") return signInPrompt(question);
  if (question.dialog === "leave") return leavePagePrompt(question);
  return question.dialog === "resend" ? resendPrompt(question) : pageDialog(question);
}
