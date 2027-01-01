// Panel of the current site: connection, blocker, stored data and permissions.

import { send, state } from "./bridge.js";
import { h } from "./dom.js";
import { isLinux, t } from "./i18n.js";
import { button, host, icon, option, toggle } from "./parts.js";
import { popover } from "./panels.js";

export const PERMISSIONS = {
  camera: "camera",
  microphone: "microphone",
  location: "map-pin",
  notifications: "bell",
  clipboard: "copy",
  downloads: "download-simple",
};

const setSite = (list) => (included) => send("set-site", { site: state.page.site, list, included });

function connection(page) {
  if (page.problem?.error === "certificate") return ["warning", "site.broken", "site.broken-detail"];
  if (page.connection === "secure") return ["lock-simple", "site.secure", "site.secure-detail"];
  if (page.connection === "insecure") {
    return ["lock-simple-open", "site.insecure", "site.insecure-detail"];
  }
  if (page.connection === "none") return ["globe", "site.none", "site.none-detail"];
  return ["globe", "site.local", "site.local-detail"];
}

function blockedHosts(page) {
  const hosts = page.blockedHosts.toSorted((a, b) => b[1] - a[1]);
  if (!hosts.length) return null;
  return h(
    "details",
    { class: "blocked-hosts", key: `hosts-${page.tab}` },
    h("summary", {}, t("blocker.details")),
    h(
      "ul",
      { tabindex: "0", "aria-label": t("blocker.details") },
      hosts.map(([name, count]) =>
        h("li", { key: name }, h("span", {}, name), h("span", { class: "count" }, String(count))),
      ),
    ),
  );
}

export function sitePanel() {
  const { page, settings } = state;
  const [symbol, title, detail] = connection(page);
  const permissions = Object.entries(page.permissions ?? {});
  const change = (permission, allow) =>
    send("set-permission", { origin: page.origin, permission, allow });
  return popover(
    { anchor: "address", align: "start", label: t("site.title"), class: "site-panel" },
    h("h2", {}, page.site ?? host(page.url)),
    h("div", { class: "state-line" }, icon(symbol), h("div", {}, h("strong", {}, t(title)), h("p", {}, t(detail)))),
    page.site && [
      option(
        "site-blocker",
        t("site.blocker"),
        settings.blocker
          ? page.blockerOff
            ? t("blocker.off-here")
            : t("blocker.count", { count: page.blocked })
          : t("blocker.off-everywhere"),
        toggle(
          "site-blocker",
          settings.blocker && !page.blockerOff,
          (isOn) => {
            setSite("unblocked")(!isOn);
            send("run", { action: "reload" });
          },
          { disabled: !settings.blocker },
        ),
      ),
      blockedHosts(page),
      option(
        "site-turbo",
        t("site.turbo"),
        t(page.turbo ? "site.turbo-on" : "site.turbo-off"),
        toggle(
          "site-turbo",
          page.turbo,
          (isOn) => {
            setSite("turbo")(isOn);
            send("run", { action: "reload" });
          },
          { disabled: isLinux() },
        ),
      ),
      state.settings.canKeep &&
        option(
          "site-kept",
          t("site.keep"),
          t(state.settings.forgetSites ? (page.kept ? "site.keep-on" : "site.keep-off") : "site.keep-all"),
          toggle("site-kept", page.kept, setSite("kept"), { disabled: !state.settings.forgetSites }),
        ),
      option(
        "site-veil",
        t("site.veil"),
        t(page.veiled ? "site.veil-on" : "site.veil-off"),
        toggle("site-veil", page.veiled, setSite("veiled"), { disabled: isLinux() }),
      ),
      page.httpAllowed &&
        settings.httpsOnly &&
        option(
          "site-http",
          t("site.http"),
          t("site.http-detail"),
          toggle("site-http", true, setSite("http")),
        ),
    ],
    permissions.length > 0 &&
      h(
        "div",
        { class: "permission-list", key: "permissions" },
        h("h3", {}, t("site.permissions")),
        permissions.map(([permission, isAllowed]) =>
          h(
            "div",
            { class: "permission", key: permission },
            icon(PERMISSIONS[permission]),
            h("span", {}, t(`permission.${permission}`)),
            h("input", {
              type: "checkbox",
              role: "switch",
              class: "switch",
              "aria-label": t(`permission.${permission}`),
              checked: isAllowed,
              onchange: (event) => change(permission, event.target.checked),
            }),
            button(t("site.forget"), () => change(permission, null), { class: "button is-small" }),
          ),
        ),
      ),
  );
}
