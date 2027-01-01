// What protects the user, on one page.

import { setting, state } from "../bridge.js";
import { h } from "../dom.js";
import { isLinux, t } from "../i18n.js";
import { isSimple } from "../look.js";
import { button, icon, siteIcon, toggle } from "../parts.js";
import { openSection } from "../settings.js";
import { group, line, switchRow, wayTo, words } from "./rows.js";

/** What cannot be turned off: on Linux, the engine writes nothing on the disk. */
export const always = () => h("span", { class: "always" }, icon("done"), t("settings.always"));

const FIELDS = { block: "blocker", hold: "holdTyped", isolate: "isolateFiles", forget: "forgetSites" };
/** The engine of Linux does not let anything be held back. */
const guards = () => Object.keys(FIELDS).filter((name) => name !== "hold" || !isLinux());
const isOn = (name) => state.settings[FIELDS[name]] || (name === "forget" && isLinux());

export const countOff = () => guards().filter((name) => !isOn(name)).length;

/** Why the blocker stops nothing although it is on. */
function blockerTrouble() {
  const { blocker, settings } = state;
  if (!settings.blocker || blocker.updating) return null;
  if (blocker.phase === "failed") return t("filters.failed");
  return blocker.updated ? null : t("filters.missing");
}

function waitingFiles() {
  const count = state.downloads.filter((item) => item.state === "dangerous").length;
  return count ? t("guard.aside", { count }) : null;
}

const NEWS = { block: blockerTrouble, isolate: waitingFiles };
const SYMBOLS = { block: "shield-check", hold: "lock-simple", isolate: "folder", forget: "broom" };
const WITH_MORE = ["hold", "isolate", "forget"];

function guardParts(name) {
  const detail = NEWS[name]?.() ?? t(`guard.${name}-detail`);
  const describe = { "aria-describedby": `${name}-detail` };
  return {
    title: t(`guard.${name}`),
    control: name === "forget" && isLinux() ? always() : toggle(name, isOn(name), (value) => setting(FIELDS[name], value), describe),
    texts: { detail, more: WITH_MORE.includes(name) && t(`guard.${name}-more`) },
    look: { class: isOn(name) ? "" : "is-off", "data-part": name },
  };
}

export function guardRow(name) {
  const { title, control, texts, look } = guardParts(name);
  return line(name, title, control, { symbol: SYMBOLS[name], ...texts, ...look });
}

/** In cells, each protection has its drawing. */
function guardCard(name) {
  const { title, control, texts, look } = guardParts(name);
  return h(
    "section",
    { ...look, class: `guard ${look.class}`, key: name },
    h("span", { class: "guard-scene", "aria-hidden": "true" }, h("span", {}, name === "forget" ? null : t(`guard.${name}-scene`))),
    words(name, title, control, texts),
    control,
  );
}

/** The names of some sites, and the way to the list where they are. */
function chips(sites) {
  return h(
    "div",
    { class: "chips" },
    sites.slice(0, 3).map((site) => h("span", { key: site }, siteIcon(null, site), site)),
    sites.length > 3 && h("span", { key: "more" }, `+${sites.length - 3}`),
    button(t("sites.add"), () => openSection("sites"), { "aria-describedby": "stay-label" }),
  );
}

function bannersRow() {
  const { blocker, hideBanners } = state.settings;
  const change = (value) => setting("hideBanners", value);
  return line("banners", t("settings.banners"), toggle("banners", blocker && hideBanners, change, { disabled: !blocker, "aria-describedby": "banners-detail" }), {
    symbol: "cookie",
    detail: t(blocker ? "settings.banners-detail" : "settings.banners-off"),
    more: blocker && t("settings.banners-more"),
  });
}

/** The sites that do not follow all the choices. */
function sitesRow() {
  const { keptSites, unblockedSites, httpSites, turboSites, veiledSites, permissions } = state.settings;
  const origins = Object.keys(permissions).map((origin) => origin.replace("https://", ""));
  const count = new Set([keptSites, unblockedSites, httpSites, turboSites, veiledSites, origins].flat()).size;
  return wayTo("sites", t("settings.sites"), t("settings.open"), {
    symbol: "camera",
    detail: count ? t("home.sites", { count }) : t("settings.sites-detail"),
  });
}

export function privacyPage() {
  const { canKeep, forgetSites, keptSites } = state.settings;
  return [
    h("div", { class: isSimple() ? "rows guards" : "guards", key: "guards" }, guards().map(isSimple() ? guardRow : guardCard)),
    group(
      "on-pages",
      bannersRow(),
      !isLinux() &&
        switchRow("refusal", t("settings.refusal"), "refuseTracking", { symbol: "prohibit", detail: t("settings.refusal-detail") }),
    ),
    group(
      "connection",
      switchRow("https", t("settings.https"), "httpsOnly", { symbol: "encrypt", detail: t("settings.https-detail") }),
      switchRow("links", t("settings.links"), "cleanLinks", { symbol: "link", detail: t("settings.links-detail") }),
    ),
    group(
      "exceptions",
      canKeep && forgetSites && line("stay", t("settings.stay-connected"), chips(keptSites), { symbol: "stay" }),
      sitesRow(),
    ),
  ];
}
