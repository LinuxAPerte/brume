// What the user can know about a file that can harm the computer, and what to do with it.

import { analyse, canAnalyse, shareChoice, verdict } from "./analysis.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { size, t } from "./i18n.js";
import { button, copy, iconButton, option, toggle } from "./parts.js";

const act = (item, action) => () => send("download", { id: item.id, action });

function signature({ state: result, signer }) {
  const name = signer ?? t("file.signer-unknown");
  return t(`file.signature-${result}`, { name });
}

function fact(name, value, props = {}) {
  return h("div", { key: name, ...props }, h("dt", {}, t(`file.${name}`)), h("dd", {}, value));
}

function facts(item) {
  const { inspection } = item;
  const isRead = inspection?.state === "done";
  const isUnreadable = inspection?.state === "failed";
  return h(
    "dl",
    { class: "file-facts" },
    fact("size", size(item.received)),
    fact("origin", item.host ?? t("file.origin-unknown")),
    fact("signature", isRead ? signature(inspection.signature) : t(isUnreadable ? "file.unreadable" : "file.reading"), {
      class: isRead && inspection.signature.state === "broken" ? "is-bad" : "",
    }),
    !isUnreadable &&
      fact(
        "sha256",
        isRead
          ? [
              h("code", {}, inspection.sha256),
              iconButton("copy", t("file.copy-sha256"), () => copy(inspection.sha256)),
            ]
          : t("file.reading"),
      ),
  );
}

function sandboxChoice(item) {
  const close = () => change({ sandbox: null });
  if (state.sandbox !== "ready") {
    return h(
      "div",
      { class: "file-choice", key: "sandbox" },
      h("p", {}, t(`sandbox.${state.sandbox}`)),
      h("div", { class: "form-actions" }, button(t("sandbox.back"), close, { autofocus: true })),
    );
  }
  const { network } = view.sandbox;
  const isMullvad = state.settings.mullvad;
  const choose = (isOn) => {
    change({ sandbox: { id: item.id, network: isOn } });
    // The warning is longer than what it replaces.
    queueMicrotask(() => document.querySelector(".file-choice .is-primary").scrollIntoView({ block: "nearest" }));
  };
  return h(
    "div",
    { class: "file-choice", key: "sandbox" },
    h("p", {}, t("sandbox.text")),
    option(
      "sandbox-network",
      t("sandbox.network"),
      t(isMullvad ? "sandbox.network-mullvad" : network ? "sandbox.network-on" : "sandbox.network-off"),
      toggle("sandbox-network", network && !isMullvad, choose, {
        disabled: isMullvad,
        "aria-describedby": "sandbox-network-detail",
      }),
    ),
    h(
      "div",
      { class: "form-actions" },
      button(t("sandbox.cancel"), close),
      button(
        t("sandbox.open"),
        () => {
          send("open-in-sandbox", { id: item.id, network: network && !isMullvad });
          close();
        },
        { class: "button is-primary", autofocus: true },
      ),
    ),
  );
}

function choices(item) {
  const named = (action) => ({ "aria-label": `${t(action)} ${item.name}` });
  const isMoving = Boolean(item.isMoving);
  return [
    h(
      "div",
      { class: "file-choices", key: "choices" },
      button(t("analysis.look"), () => analyse(item), { disabled: isMoving || !canAnalyse(item), ...named("analysis.look") }),
      button(t("sandbox.choose"), () => change({ sandbox: { id: item.id, network: false } }), {
        disabled: isMoving || item.inspection?.state === "failed",
        ...named("sandbox.choose"),
      }),
    ),
    item.state === "dangerous" &&
      h(
        "div",
        { class: "file-choices is-decision", key: "decision" },
        givingButton(t("download.keep"), `${item.id} ${item.name}`, act(item, "keep"), {
          // The answer is about the file that is described.
          disabled: isMoving || item.inspection?.state === "running",
          ...named("download.keep"),
        }),
        button(t("download.delete"), act(item, "delete"), {
          class: "button is-primary",
          disabled: isMoving,
          ...named("download.delete"),
        }),
      ),
  ];
}

function lowerPart(item) {
  if (view.sandbox?.id === item.id) return sandboxChoice(item);
  if (view.sharing === item.id && item.analysis?.canSend) return shareChoice(item);
  return choices(item);
}

export function fileCheck(item) {
  return h(
    "div",
    { class: "file-check", key: "check" },
    facts(item),
    verdict(item),
    lowerPart(item),
  );
}
