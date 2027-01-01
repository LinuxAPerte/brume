// The card of a new version of Brume, and what the settings say of it.

import { send, setting, showsPage, state } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { date, language, t } from "./i18n.js";
import { button, icon, option, progress, toggle } from "./parts.js";

const ask = (command) => () => send(command);

/** What went wrong last, or nothing. */
const trouble = ({ trouble }) => trouble && t(`update.${trouble}`);

/** What the user can do with the version that was found. */
function actions({ phase, version, canInstall }) {
  const strong = (label, command) =>
    givingButton(t(label), `${command} ${version}`, ask(command), { class: "button is-small is-primary" });
  if (phase === "ready") return [strong("update.restart", "restart-to-update")];
  if (phase === "downloading") return [];
  // Where Brume cannot replace itself, the page of the version has everything.
  return canInstall ? [strong("update.install", "install-update")] : [strong("update.changes", "open-update-page")];
}

export function updateCard() {
  const { update } = state;
  if (!update?.isShown) return null;
  const { phase, version, notes, canInstall } = update;
  const isReady = phase === "ready";
  return h(
    "section",
    { class: `update-card ${showsPage() ? "is-docked" : ""}`, role: "status", key: "update" },
    icon("mist"),
    h(
      "div",
      { class: "update-text" },
      h("strong", {}, t(isReady ? "update.ready" : "update.found", { version })),
      isReady
        ? h("p", {}, t("update.ready-detail"))
        : h("ul", {}, notes[language()].map((line) => h("li", {}, line))),
      phase === "downloading" && progress(t("update.downloading", update), update.progress / 100),
      trouble(update) && h("p", { class: "update-trouble" }, trouble(update)),
    ),
    h(
      "div",
      { class: "update-actions" },
      button(t("update.later"), ask("postpone-update"), { class: "button is-small" }),
      canInstall && button(t("update.changes"), ask("open-update-page"), { class: "button is-small" }),
      actions(update),
    ),
  );
}

function status(update) {
  const { phase, version, checked } = update;
  if (phase === "searching") return t("update.searching");
  if (phase === "downloading") return t("update.downloading", update);
  if (phase === "ready") return `${t("update.ready", { version })}. ${t("update.ready-detail")}`;
  if (trouble(update)) return trouble(update);
  if (version) return t("update.waiting", { version });
  return checked ? t("update.current", { date: date(checked) }) : t("update.unknown");
}

/** The state of the version, and the choice to look for the next ones. */
export function updateRow() {
  const { update } = state;
  if (!update) return null;
  return [
    h(
      "div",
      { class: "option", key: "update" },
      icon("arrow-clockwise"),
      h("div", { class: "option-text" }, h("span", {}, t("update.title")), h("p", { role: "status" }, status(update))),
      h(
        "div",
        { class: "update-actions" },
        update.version && actions(update),
        ["idle", "searching"].includes(update.phase) &&
          button(t("update.search"), ask("check-updates"), { disabled: update.phase === "searching" }),
      ),
    ),
    option(
      "update-check",
      t("update.check"),
      t("update.check-detail"),
      toggle("update-check", state.settings.updateCheck, (isOn) => setting("updateCheck", isOn)),
      "bell",
    ),
  ];
}
