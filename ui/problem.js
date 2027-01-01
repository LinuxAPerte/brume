// What replaces a page that cannot be shown: what happened, and what to do.

import { focusAddress } from "./address.js";
import { coast, stroke } from "./art.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { t } from "./i18n.js";
import { button, host, progress } from "./parts.js";
import { mayTakeKeyboard } from "./writing.js";

const run = (action) => () => send("run", { action });

/** The stroke of each problem. */
const STROKES = {
  http: "waiting",
  blocked: "danger",
  phishing: "danger",
  certificate: "danger",
  crash: "error",
  "name-not-found": "searching",
  offline: "asleep",
  timeout: "error",
  "sign-in": "waiting",
  "proxy-sign-in": "waiting",
};

/** What stopped the page on screen: a key of `STROKES`, or another error. */
function cause() {
  const { problem } = state.page;
  if (problem.kind === "unencrypted") return "http";
  if (problem.kind === "blocked" || problem.kind === "phishing") return problem.kind;
  if (problem.kind === "crashed") return "crash";
  if (state.settings.mullvad && state.proxy === "unreachable") return "proxy";
  return problem.error;
}

/** What the problem on screen looks like. */
export const problemMood = () => STROKES[cause()] ?? "error";

function screen(title, texts, ...actions) {
  return h(
    "div",
    { class: "problem", key: `problem-${cause()}`, role: "alert" },
    coast(),
    h(
      "div",
      { class: "problem-content" },
      stroke(problemMood()),
      h("h1", {}, title),
      texts.map((text) => h("p", {}, text)),
      actions,
    ),
  );
}

/** Given from the one that helps the most, which ends the line as in the questions. */
const actionRow = (...buttons) => h("div", { class: "problem-actions" }, buttons.reverse());

const primary = () => ({ class: "button is-primary", autofocus: mayTakeKeyboard() });

const mullvadMode = (props) =>
  button(t("error.mullvad-settings"), () => change({ panel: { name: "mullvad" } }), { ...props, key: "panel" });

const retry = (props) => button(t("retry"), run("reload"), { ...props, key: "retry" });

function goBack(props) {
  const [label, action] = state.page.canGoBack ? ["problem.back", "back"] : ["tab.close", "close-tab"];
  return button(t(label), run(action), { ...props, key: "back" });
}

function unencrypted(page) {
  const site = page.site ?? host(page.url);
  const isKept = view.rememberHttp?.tab === page.tab && view.rememberHttp.isOn;
  return screen(
    t("http.title", { site }),
    [t("http.text"), t("http.advice")],
    h(
      "label",
      { class: "check" },
      h("input", {
        type: "checkbox",
        checked: isKept,
        onchange: (event) =>
          change({ rememberHttp: { tab: page.tab, isOn: event.target.checked } }),
      }),
      t("http.remember", { site }),
    ),
    actionRow(
      goBack(primary()),
      givingButton(t("http.continue"), page.url, () => send("accept-http", { remember: isKept }), { key: "continue" }),
    ),
  );
}

/** Opening the page takes two gestures: the first one only shows the button of the second one, with the risk. */
function phishing({ tab, problem: { address } }) {
  const place = `${tab} ${address}`;
  const isAsked = view.risk === place;
  return screen(
    t("phishing.title"),
    [t("phishing.text", { site: host(address) }), isAsked && t("phishing.risk")].filter(Boolean),
    actionRow(
      goBack(primary()),
      isAsked
        ? givingButton(t("phishing.open"), address, () => send("open-blocked-page"), { key: "open" })
        : button(t("phishing.more"), () => change({ risk: place }), { key: "more" }),
    ),
  );
}

/** The action that is most likely to help, then another one. */
function remedies(error, address) {
  // A wrong certificate is never accepted, and trying again rarely helps.
  if (error === "certificate") return [goBack(primary()), retry()];
  if (error === "share") return [mullvadMode(primary()), goBack()];
  if (error === "name-not-found") {
    return [button(t("error.name-not-found-edit"), focusAddress, { ...primary(), key: "edit" }), retry()];
  }
  const { pathname, search, origin } = URL.parse(address) ?? {};
  if (error === "too-many-redirects" && `${pathname}${search}` !== "/") {
    const open = () => send("navigate", { input: `${origin}/` });
    return [button(t("error.too-many-redirects-home"), open, { ...primary(), key: "home" }), goBack()];
  }
  return [retry(primary()), goBack()];
}

export function problemPage() {
  const { page } = state;
  const error = cause();
  if (error === "http") return unencrypted(page);
  if (error === "phishing") return phishing(page);
  if (error === "blocked") {
    return screen(
      t("blocked.title", { site: host(page.problem.address) }),
      [t("blocked.text"), t("blocked.advice")],
      actionRow(
        goBack(primary()),
        givingButton(t("blocked.open"), page.problem.address, () => send("open-blocked-page"), { key: "open" }),
      ),
    );
  }
  if (error === "crash") {
    return screen(t("crash.title"), [t("crash.text")], actionRow(button(t("action.reload"), run("reload"), { ...primary(), key: "retry" }), goBack()));
  }
  if (error === "proxy") {
    return screen(
      t("proxy.title"),
      [t("proxy.text"), t("proxy.advice")],
      actionRow(
        button(
          t("retry"),
          () => {
            send("check-proxy");
            run("reload")();
          },
          { ...primary(), key: "retry" },
        ),
        mullvadMode(),
      ),
    );
  }
  const site = host(page.url);
  return screen(
    t(`error.${error}`, { site }),
    [t(`error.${error}-text`, { site })],
    actionRow(...remedies(error, page.url)),
  );
}

/** While the first answer of a site is awaited. */
export function loadingPage() {
  const site = host(state.page.url);
  return h(
    "div",
    { class: "loading", role: "status", key: `loading-${state.page.tab}` },
    stroke(state.page.loading ? "loading" : "asleep"),
    h("p", {}, state.page.loading ? t("loading", { site }) : t("stopped", { site })),
    state.page.loading
      ? progress(t("loading", { site }), null)
      : button(t("action.reload"), run("reload"), { class: "button is-primary" }),
  );
}
