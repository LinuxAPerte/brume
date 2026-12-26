// What protects the user, on one page.

import { send, setting, state } from "../bridge.js";
import { h } from "../dom.js";
import { date, isLinux, t } from "../i18n.js";
import { mullvadSwitch } from "../mullvad.js";
import { button, icon, iconButton, siteIcon, toggle } from "../parts.js";
import { openSection } from "../settings.js";
import { connection } from "./rows.js";

/** What cannot be turned off. */
export const always = () => h("span", { class: "always" }, icon("done"), t("settings.always"));

function guard(name, symbol, control, facts) {
  return h(
    "section",
    { class: "guard", "data-part": name, key: name },
    h("span", { class: "guard-scene", "aria-hidden": "true" }, h("span", {}, name === "forget" ? null : t(`guard.${name}-scene`))),
    icon(symbol),
    h("h2", {}, t(`guard.${name}`)),
    control,
    h("p", {}, t(`guard.${name}-detail`)),
    h("ul", {}, facts.filter(Boolean).map((fact) => h("li", { key: fact }, icon("done"), fact))),
  );
}

function filterFacts() {
  const { blocker } = state;
  if (blocker.updating) return [t("filters.updating")];
  if (blocker.phase === "failed") return [t("filters.failed")];
  if (!blocker.updated) return [t("filters.missing")];
  return [
    t("guard.filters", { count: blocker.filters }),
    blocker.updateFailed ? t("filters.update-failed") : t("guard.updated", { date: date(blocker.updated) }),
  ];
}

/** The names of some sites, and the way to the whole list. */
export function chips(sites, page = "sites") {
  return h(
    "div",
    { class: "chips" },
    sites.slice(0, 3).map((site) => h("span", { key: site }, siteIcon(null, site), site)),
    sites.length > 3 && h("span", { key: "more" }, `+${sites.length - 3}`),
    iconButton("plus", t("sites.add"), () => openSection(page)),
  );
}

export function row(symbol, title, detail, control) {
  return h(
    "div",
    { class: "option", key: title },
    icon(symbol),
    h("div", { class: "option-text" }, h("span", {}, title), detail && h("p", {}, detail)),
    control,
  );
}

export function privacyPage() {
  const { blocker, keptSites, permissions } = state.settings;
  const answers = Object.values(permissions).reduce((count, kept) => count + Object.keys(kept).length, 0);
  const aside = state.downloads.filter((item) => item.state === "dangerous").length;
  return [
    h(
      "div",
      { class: "guards", key: "guards" },
      guard("block", "color-shield", toggle("blocker", blocker, (value) => setting("blocker", value), { "aria-label": t("settings.blocker") }), filterFacts()),
      guard("hold", "color-lock", always(), [t("guard.hold-fact")]),
      guard("isolate", "color-vault", always(), [aside ? t("guard.aside", { count: aside }) : t("guard.isolate-fact")]),
      guard("forget", "color-forget", always(), [keptSites.length ? t("guard.kept", { count: keptSites.length }) : t("guard.forget-fact")]),
    ),
    h("h2", { key: "connection-title" }, t("settings.connection")),
    h("section", { class: "rows", key: "connection" }, connection(), mullvadSwitch("mullvad-switch", "tunnel")),
    h("h2", { key: "exceptions-title" }, t("settings.exceptions")),
    h(
      "section",
      { class: "rows", key: "exceptions" },
      !isLinux() && row("stay", t("settings.stay-connected"), null, chips(keptSites)),
      row(
        "camera",
        t("settings.permissions"),
        t("settings.permissions-detail"),
        button([answers ? t("settings.answers", { count: answers }) : t("settings.no-answer"), icon("caret-right")], () => openSection("sites")),
      ),
      row(
        "list-magnifying-glass",
        t("filters.title"),
        t("guard.updated-detail"),
        button(t("filters.update"), () => send("update-filters"), {
          disabled: state.blocker.updating || state.blocker.phase !== "ready",
        }),
      ),
    ),
  ];
}
