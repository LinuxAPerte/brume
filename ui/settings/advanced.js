// What few people need: the memory, the proxy, and the lists of the blocker.

import { send, setting, state, view } from "../bridge.js";
import { h } from "../dom.js";
import { date, t } from "../i18n.js";
import { isSimple } from "../look.js";
import { mullvadSwitch } from "../mullvad.js";
import { button, icon } from "../parts.js";
import { siteList } from "../sites.js";
import { choice, group, line, switchRow } from "./rows.js";

function memoryRow() {
  const { memorySaver } = state.settings;
  const control = choice("memory", memorySaver, ["economical", "balanced", "off"], (value) => setting("memorySaver", value));
  return line("memory", t("settings.memory-saver"), control, {
    symbol: "moon",
    detail: t(`memory.${memorySaver}-detail`),
    more: memorySaver !== "off" && t(`memory.${memorySaver}-more`),
  });
}

/** They only draw the simple style. */
function fastBarsRow() {
  const title = t("settings.fast-bars");
  if (!isSimple()) return line("fast-bars", title, null, { symbol: "gauge", detail: t("settings.fast-bars-simple") });
  return switchRow("fast-bars", title, "fastBars", { symbol: "gauge", detail: t("settings.fast-bars-detail"), more: t("settings.fast-bars-more") });
}

const mullvadRow = (control) =>
  line("mullvad-switch", t("mullvad.title"), control, { symbol: "tunnel", detail: t("mullvad.short"), more: t("mullvad.more") });

function proxyForm() {
  const { proxyHost, proxyPort } = state.settings;
  return h(
    "form",
    {
      class: "option",
      key: `proxy-${proxyHost}-${proxyPort}-${view.refusals ?? 0}`,
      onsubmit: (event) => {
        event.preventDefault();
        const { host, port } = Object.fromEntries(new FormData(event.target));
        setting("proxy", { host: host.trim(), port: Number(port) });
      },
    },
    icon("plug"),
    h(
      "div",
      { class: "option-text" },
      h("span", { id: "proxy-label" }, t("mullvad.proxy")),
      h("p", {}, t("mullvad.proxy-detail")),
    ),
    h(
      "div",
      { class: "proxy-fields" },
      h("input", { class: "input", name: "host", "aria-label": t("mullvad.host"), initial: proxyHost, required: true, spellcheck: "false" }),
      h("input", { class: "input is-port", name: "port", type: "number", min: "1", max: "65535", "aria-label": t("mullvad.port"), initial: proxyPort, required: true }),
      h("button", { type: "submit", class: "button", "aria-describedby": "proxy-label" }, t("save")),
    ),
  );
}

function filtersState() {
  const { filters, updated, updating, updateFailed, phase } = state.blocker;
  if (updating) return t("filters.updating");
  if (phase === "failed") return t("filters.failed");
  if (!updated) return t("filters.missing");
  if (updateFailed) return t("filters.update-failed");
  return `${t("guard.filters", { count: filters })}, ${t("guard.updated", { date: date(updated) })}`;
}

function filtersRow() {
  const { updating, phase } = state.blocker;
  const control = button(t("filters.update"), () => send("update-filters"), {
    id: "filters",
    "aria-describedby": "filters-label",
    disabled: updating || phase !== "ready",
  });
  return line("filters", t("filters.title"), control, {
    symbol: "list-magnifying-glass",
    detail: filtersState(),
    more: t("guard.updated-detail"),
  });
}

export const advancedPage = () => [
  group("memory", memoryRow(), siteList("awake", state.settings.awakeSites), fastBarsRow()),
  group("mullvad", mullvadSwitch("mullvad-switch", mullvadRow), proxyForm()),
  group("filters", filtersRow()),
];
