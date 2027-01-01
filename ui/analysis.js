// What VirusTotal knows about a file, and the settings of these requests.

import { stroke } from "./art.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { date, isLinux, t } from "./i18n.js";
import { button, icon, option, toggle } from "./parts.js";
import { openSection } from "./settings.js";
import { rest } from "./settings/rows.js";
import { open } from "./suggest.js";

const KEY_PAGE = "https://www.virustotal.com/gui/my-apikey";
const reportPage = (item) => `https://www.virustotal.com/gui/file/${item.inspection.sha256}`;

/** The page being read stays where it is. */
const visit = (address, event) => open(address, { altKey: true, ctrlKey: event.ctrlKey });

const ask = (action, data = {}) => send("analysis", { action, ...data });
const isBusy = (item) => ["asking", "sending"].includes(item.analysis?.state);

export function analyse(item) {
  if (state.analysis.isOn) ask("look", { id: item.id });
  else openSection("analysis");
}

export function canAnalyse(item) {
  return item.inspection?.state === "done" && !isBusy(item);
}

function words({ state: name, flagged, engines, date: time, reason, canSend }) {
  if (name === "failed") return [t(`analysis.failed-${reason}`)];
  if (name === "unknown") return [t("analysis.unknown"), !canSend && t("analysis.too-big")];
  if (name !== "report") return [t(`analysis.${name}`)];
  return [
    flagged ? t("analysis.flagged", { count: flagged, engines }) : t("analysis.nothing", { engines }),
    flagged === 1 && t("analysis.one-detail"),
    flagged === 0 && t("analysis.nothing-detail"),
    time && t("analysis.date", { date: date(time) }),
  ];
}

const MOODS = { asking: "searching", sending: "loading", failed: "error" };

function verdictMood({ state: name, flagged }) {
  if (name === "report") return flagged ? "danger" : "nothing";
  return MOODS[name] ?? "waiting";
}

export function verdict(item) {
  const { analysis } = item;
  if (!analysis) return null;
  const [first, ...others] = words(analysis).filter(Boolean);
  const isKnown = ["report", "unfinished"].includes(analysis.state);
  return h(
    "div",
    { class: `verdict ${analysis.flagged ? "is-bad" : ""}`, key: "verdict", role: "status" },
    stroke(verdictMood(analysis), { isSmall: true }),
    h(
      "div",
      {},
      h("p", { class: "verdict-title" }, first),
      others.map((text) => h("p", { key: text }, text)),
      (isKnown || analysis.canSend) &&
        h(
          "div",
          { class: "verdict-links" },
          isKnown && button(t("analysis.report"), (event) => visit(reportPage(item), event)),
          analysis.canSend && button(t("analysis.send"), () => change({ sharing: item.id }), {
              disabled: view.sharing === item.id,
            }),
        ),
    ),
  );
}

/** Asked each time: a file that was sent cannot be taken back. */
export function shareChoice(item) {
  const close = () => change({ sharing: null });
  return h(
    "div",
    { class: "file-choice", key: "sharing", role: "group", "aria-labelledby": "sharing-title" },
    h("p", { id: "sharing-title", class: "verdict-title" }, t("analysis.share-title", { name: item.name })),
    h("p", {}, t("analysis.share-text")),
    h(
      "div",
      { class: "form-actions" },
      button(t("cancel"), close, { autofocus: true }),
      button(
        t("analysis.share"),
        () => {
          ask("send", { id: item.id });
          close();
        },
      ),
    ),
  );
}

function keyForm() {
  return h(
    "form",
    {
      class: "option",
      // A new form forgets the key that was typed.
      key: `key-${view.refusals ?? 0}`,
      onsubmit: (event) => {
        event.preventDefault();
        const field = event.target.elements.key;
        ask("set-key", { key: field.value.trim() });
        field.value = "";
      },
    },
    icon("key"),
    h(
      "div",
      { class: "option-text" },
      h("label", { for: "analysis-key" }, t("analysis.key")),
      h("p", {}, t("analysis.key-detail")),
    ),
    h(
      "div",
      { class: "key-fields" },
      h("input", {
        id: "analysis-key",
        class: "input",
        name: "key",
        type: "password",
        autocomplete: "off",
        spellcheck: "false",
        required: true,
      }),
      h("button", { type: "submit", class: "button" }, t("save")),
    ),
  );
}

export function analysisSection() {
  if (isLinux()) return h("p", { class: "vault-help" }, t("analysis.unavailable"));
  const { hasKey, isOn } = state.analysis;
  return [
    h("div", { class: "vault-help", key: "text" }, h("p", {}, t("analysis.text")), rest("VirusTotal", t("analysis.more"))),
    hasKey
      ? [
          option(
            "analysis-on",
            t("analysis.on"),
            t("analysis.on-detail"),
            toggle("analysis-on", isOn, (value) => ask("turn", { on: value })),
            "file-magnifying-glass",
          ),
          h(
            "div",
            { class: "option", key: "forget" },
            icon("key"),
            h("div", { class: "option-text" }, h("span", {}, t("analysis.key")), h("p", {}, t("analysis.key-kept"))),
            button(t("analysis.forget"), () => ask("forget-key")),
          ),
        ]
      : [
          keyForm(),
          h(
            "div",
            { class: "option", key: "get" },
            icon("question"),
            h("div", { class: "option-text" }, h("span", {}, t("analysis.get")), h("p", {}, t("analysis.get-detail"))),
            button(t("analysis.open-site"), (event) => visit(KEY_PAGE, event)),
          ),
        ],
  ];
}
