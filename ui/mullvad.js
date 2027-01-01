// State of the Mullvad mode, always visible in the toolbar, and its panel.

import { change, send, setting, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { button, icon, option, toggle } from "./parts.js";
import { popover, togglePanel } from "./panels.js";

export function mullvadButton() {
  const { proxy } = state;
  const isOn = state.settings.mullvad;
  const status = isOn && proxy === "off" ? "checking" : proxy;
  const text = t(`mullvad.${isOn ? status : "off"}`);
  return h(
    "button",
    {
      type: "button",
      id: "mullvad-button",
      class: `mullvad-button is-${isOn ? status : "off"}`,
      title: text,
      "aria-label": text,
      "aria-expanded": view.panel?.name === "mullvad",
      key: "mullvad",
      onclick: () => togglePanel("mullvad"),
    },
    icon("tunnel"),
    isOn && h("span", {}, t(`mullvad.${status}-short`)),
  );
}

/** Turning the mode on without the proxy would block every page: the user must know it first. */
export function turnOn() {
  change({ probing: "checking" });
  send("probe-proxy");
}

export function setProbe({ reachable }) {
  if (view.probing !== "checking") return;
  if (reachable) setting("mullvad", true);
  change({ probing: reachable ? null : "failed" });
}

/** `draw` puts the switch in its line. */
export function mullvadSwitch(id, draw) {
  const { settings } = state;
  return [
    draw(
      toggle(id, settings.mullvad || view.probing === "checking", (isOn) => {
        if (isOn) turnOn();
        else {
          change({ probing: null });
          setting("mullvad", false);
        }
      }),
    ),
    view.probing === "failed" &&
      !settings.mullvad &&
      h(
        "div",
        { class: "notice-box", role: "alert", key: "probe" },
        h("p", {}, t("mullvad.probe-failed", { host: settings.proxyHost, port: String(settings.proxyPort) })),
        h(
          "div",
          { class: "form-actions" },
          button(t("mullvad.anyway"), () => {
            change({ probing: null });
            setting("mullvad", true);
          }),
          button(t("retry"), turnOn, { class: "button is-primary" }),
        ),
      ),
    settings.mullvad &&
      h(
        "p",
        { class: "mullvad-status", role: "status", key: "status" },
        t(`mullvad.${state.proxy === "off" ? "checking" : state.proxy}`),
      ),
  ];
}

export function mullvadPanel() {
  return popover(
    { anchor: "mullvad-button", label: t("mullvad.title"), class: "mullvad-panel" },
    mullvadSwitch("mullvad-panel-switch", (control) => option("mullvad-panel-switch", t("mullvad.title"), t("mullvad.detail"), control)),
    state.settings.mullvad &&
      state.proxy === "unreachable" &&
      h("div", { class: "form-actions" }, button(t("retry"), () => send("check-proxy"))),
  );
}
