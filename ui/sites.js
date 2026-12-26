// Settings that differ for some sites.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { isLinux, t } from "./i18n.js";
import { iconButton } from "./parts.js";
import { PERMISSIONS } from "./site.js";

export function siteList(list, sites) {
  const text = view.newSite?.[list] ?? "";
  const type = (value) => change({ newSite: { ...view.newSite, [list]: value } });
  return h(
    "div",
    { class: "site-list", key: list },
    h("h3", { id: `sites-${list}` }, t(`sites.${list}`)),
    h("p", {}, t(`sites.${list}-detail`)),
    sites.length > 0 &&
      h(
        "ul",
        { "aria-labelledby": `sites-${list}` },
        sites.map((site) =>
          h(
            "li",
            { key: site },
            h("span", {}, site),
            iconButton("x", t("sites.remove", { site }), () =>
              send("set-site", { site, list, included: false }),
            ),
          ),
        ),
      ),
    h(
      "form",
      {
        onsubmit: (event) => {
          event.preventDefault();
          if (!text.trim()) return;
          send("set-site", { site: text, list, included: true });
          type("");
        },
      },
      h("input", {
        class: "input",
        type: "text",
        spellcheck: "false",
        placeholder: t("sites.placeholder"),
        "aria-label": `${t(`sites.${list}`)}: ${t("sites.placeholder")}`,
        value: text,
        oninput: (event) => type(event.target.value),
      }),
      h("button", { type: "submit", class: "button", disabled: !text.trim() }, t("sites.add")),
    ),
  );
}

function permissionList() {
  const origins = Object.entries(state.settings.permissions);
  return h(
    "div",
    { class: "site-list", key: "permissions" },
    h("h3", {}, t("site.permissions")),
    h("p", {}, t(origins.length ? "sites.permissions-detail" : "sites.permissions-empty")),
    origins.length > 0 &&
      h(
        "ul",
        {},
        origins.flatMap(([origin, answers]) =>
          Object.entries(answers).map(([permission, allow]) => {
            const answer = t(allow ? "sites.allowed" : "sites.refused");
            const site = origin.replace("https://", "");
            const name = PERMISSIONS[permission] ? t(`permission.${permission}`) : permission;
            return h(
              "li",
              { key: `${origin}-${permission}` },
              h("span", {}, site),
              h("span", { class: "answer" }, `${name} · ${answer}`),
              iconButton("x", t("sites.remove", { site }), () =>
                send("set-permission", { origin, permission, allow: null }),
              ),
            );
          }),
        ),
      ),
  );
}

export function siteLists() {
  const { keptSites, unblockedSites, httpSites, turboSites, veiledSites } = state.settings;
  return [
    // The engine of Linux keeps nothing on the disk, and shared screens show the whole window.
    !isLinux() && siteList("kept", keptSites),
    siteList("unblocked", unblockedSites),
    siteList("http", httpSites),
    !isLinux() && siteList("turbo", turboSites),
    !isLinux() && siteList("veiled", veiledSites),
    permissionList(),
  ];
}
