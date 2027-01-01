// The assistant that brings the data of another browser, in the settings page.

import { change, send, setting, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { date, isLinux, t } from "./i18n.js";
import { button, icon, option, progress, toggle } from "./parts.js";
import { openSection } from "./settings.js";
import { extensionsOffer } from "./settings/extensions.js";

const NAMES = { chrome: "Chrome", edge: "Edge", brave: "Brave", firefox: "Firefox" };

/** Rows drawn at once: a history can hold thousands of sites. */
const ROWS = 100;

const ask = (step, data) => send("import", { step, ...data });

function row(title, detail, ...controls) {
  return h(
    "div",
    { class: "option", key: title },
    h("div", { class: "option-text" }, h("span", {}, title), detail && h("p", {}, detail)),
    controls,
  );
}

/** `Default` is the only profile of most people, and means nothing to them. */
const sourceName = ({ browser, profile }) =>
  profile === "Default" ? NAMES[browser] : t("import.source", { browser: NAMES[browser], profile });

export function passwordsFile() {
  const choose = () => {
    // The result is shown there.
    openSection("moving");
    ask("choose-passwords");
  };
  return row(
    t("import.passwords"),
    t("import.passwords-detail"),
    !isLinux() && button(t("import.choose-file"), choose),
  );
}

function closed() {
  return row(
    t("import.title"),
    t("import.detail"),
    button(t("import.start"), () => ask("start"), { class: "button is-primary" }),
  );
}

function sources({ sources: found, failure }) {
  return [
    failure &&
      h(
        "p",
        { class: "import-error", role: "alert", key: "error" },
        icon("warning"),
        t(`import.${failure.error}`, { browser: NAMES[failure.browser] }),
      ),
    found.length === 0 && !failure && h("p", { key: "none" }, t("import.none")),
    found.map((source, index) =>
      row(
        sourceName(source),
        t(source.browser === "firefox" ? "import.gives-cookies" : "import.gives"),
        button(t("import.read"), () => ask("read", { source: index })),
      ),
    ),
    passwordsFile(),
    footer(button(t("cancel"), () => ask("close"))),
  ];
}

const footer = (...buttons) => h("div", { class: "import-footer", key: "footer" }, buttons);

const waiting = (key) => () => [
  h("p", { key: "text", role: "status" }, t(key)),
  progress(t(key), null, { key: "progress" }),
];

/** What is ticked, for the preview on the screen. */
function selection(preview) {
  if (view.selection?.preview !== preview) {
    // The bookmarks show the sites that matter to the user.
    const sites = preview.sites.filter((row) => row.bookmarks > 0).map((row) => row.site);
    view.selection = { preview, sites: new Set(sites), filter: "", shown: ROWS, keep: !isLinux() };
  }
  return view.selection;
}

const select = (changes) => change({ selection: { ...view.selection, ...changes } });

function tick(sites, isTicked) {
  const ticked = new Set(view.selection.sites);
  for (const { site } of sites) isTicked ? ticked.add(site) : ticked.delete(site);
  select({ sites: ticked });
}

function siteRow(site) {
  const parts = ["bookmarks", "pages", "cookies"].filter((kind) => site[kind] > 0);
  return h(
    "li",
    { key: site.site },
    h(
      "label",
      { class: "check" },
      h("input", {
        type: "checkbox",
        checked: view.selection.sites.has(site.site),
        onchange: (event) => tick([site], event.target.checked),
      }),
      h("span", {}, site.site),
    ),
    h("span", { class: "answer" }, parts.map((kind) => t(`import.${kind}`, { count: site[kind] })).join(" · ")),
  );
}

function siteRows(sites, shown) {
  return [
    h("ul", { key: "rows" }, sites.slice(0, shown).map(siteRow)),
    sites.length > shown &&
      button(t("import.more", { count: Math.min(ROWS, sites.length - shown) }), () => select({ shown: shown + ROWS }), {
        class: "button is-small",
        key: "more",
      }),
  ];
}

function preview({ source, preview: found }) {
  const { sites: ticked, filter, shown, keep } = selection(found);
  const matching = found.sites.filter(({ site }) => site.includes(filter.trim().toLowerCase()));
  const sites = matching.filter((site) => !site.isTracker);
  const trackers = matching.filter((site) => site.isTracker);
  const left = [
    found.duplicates > 0 && t("import.duplicates", { count: found.duplicates }),
    found.leftOut > 0 && t("import.left-out", { count: found.leftOut }),
  ].filter(Boolean);
  return [
    h("h3", { key: "title" }, sourceName(source)),
    h("p", { key: "help" }, t("import.pick")),
    !found.hasCookies && h("p", { key: "protected" }, t("import.protected", { browser: NAMES[source.browser] })),
    left.length > 0 && h("p", { class: "answer", key: "left" }, left.join(" ")),
    h(
      "div",
      { class: "import-tools", key: "tools" },
      h("input", {
        class: "input",
        type: "text",
        spellcheck: "false",
        placeholder: t("import.filter"),
        "aria-label": t("import.filter"),
        value: filter,
        oninput: (event) => select({ filter: event.target.value, shown: ROWS }),
      }),
      button(t("import.all"), () => tick(sites, true)),
      button(t("import.nothing"), () => tick(matching, false)),
    ),
    h(
      "div",
      { class: "site-list import-sites", key: "sites" },
      sites.length ? siteRows(sites, shown) : h("p", {}, t("import.no-site")),
      trackers.length > 0 &&
        h(
          "details",
          { key: "trackers" },
          h("summary", {}, t("import.trackers", { count: trackers.length })),
          h("p", {}, t("import.trackers-detail")),
          h("ul", {}, trackers.slice(0, ROWS).map(siteRow)),
        ),
    ),
    !isLinux() &&
      option("import-keep", t("import.keep"), t("import.keep-detail"), toggle("import-keep", keep, (isOn) => select({ keep: isOn }))),
    footer(
      button(t("cancel"), () => ask("close")),
      button(t("import.confirm", { count: ticked.size }), () => ask("confirm", { sites: [...ticked], keep }), {
        class: "button is-primary",
        disabled: ticked.size === 0,
      }),
    ),
  ];
}

function passwordsResult({ added, known, different, refused, file }) {
  return h(
    "div",
    { class: "import-passwords", key: "passwords" },
    h("h3", {}, t("import.passwords")),
    h(
      "ul",
      { class: "import-results" },
      h("li", {}, t("import.passwords-added", { count: added })),
      known > 0 && h("li", {}, t("import.passwords-known", { count: known })),
      different > 0 && h("li", {}, t("import.passwords-different", { count: different })),
      refused.length > 0 &&
        h(
          "li",
          {},
          t("import.passwords-refused", { count: refused.length, lines: refused.slice(0, 10).join(", ") + (refused.length > 10 ? "…" : "") }),
        ),
    ),
    file &&
      h(
        "div",
        { class: "notice-box import-file", key: "file" },
        icon("warning"),
        h("p", {}, t("import.file", { file })),
        button(t("import.erase-file"), () => ask("erase-file"), { class: "button is-primary" }),
      ),
  );
}

function signIn(browser, sites) {
  const open = (site) => send("navigate", { input: `https://${site}`, newTab: true, background: true });
  return h(
    "div",
    { class: "import-sign-in", key: "sign-in" },
    h("h3", {}, t("import.sign-in")),
    h("p", {}, t("import.sign-in-detail", { browser: NAMES[browser] })),
    h(
      "div",
      { class: "import-links" },
      sites.slice(0, 24).map((site) => button(site, () => open(site), { class: "button is-small", key: site })),
    ),
  );
}

/** Once, after the first import that brings a bar. */
function barOffer() {
  const { bookmarksBar } = state.settings;
  const isShown = bookmarksBar !== "never";
  const show = () => setting("bookmarksBar", isShown ? "never" : "always");
  return h("div", { class: "rows", key: "bar" }, option("import-bar", t("import.bar"), t("import.bar-detail"), toggle("import-bar", isShown, show), "bookmarks"));
}

function done({ summary }) {
  const { browser, passwords } = summary;
  const results = ["bookmarks", "pages", "cookies", "kept", "known"].filter((kind) => summary[kind] > 0);
  return [
    h("h3", { key: "title", role: "status" }, t("import.done")),
    browser &&
      h(
        "ul",
        { class: "import-results", key: "results" },
        results.length
          ? results.map((kind) => h("li", { key: kind }, t(`import.${kind}`, { count: summary[kind] })))
          : h("li", {}, t("import.nothing-new")),
      ),
    summary.offersBar && barOffer(),
    passwords ? passwordsResult(passwords) : passwordsFile(),
    browser && h("p", { class: "import-left", key: "left" }, t("import.left", { browser: NAMES[browser] })),
    summary.extensions.length > 0 && extensionsOffer(summary.extensions),
    summary.signIn.length > 0 && signIn(browser, summary.signIn),
    footer(
      button(t("import.undo"), () => ask("undo", { id: summary.id }), {
        disabled: !state.import.records.some(({ id }) => id === summary.id),
      }),
      button(t("import.finish"), () => ask("close"), { class: passwords?.file ? "button" : "button is-primary" }),
    ),
  ];
}

const STEPS = {
  closed,
  sources,
  reading: waiting("import.reading"),
  preview,
  adding: waiting("import.adding"),
  done,
};

function past() {
  const { records, pages } = state.import;
  return [
    pages > 0 &&
      row(
        t("import.history"),
        t("import.history-detail", { count: pages }),
        button(t("import.clear"), () => ask("clear-history")),
      ),
    records.map((record) => {
      const parts = ["bookmarks", "pages", "cookies", "passwords-count"].filter((kind) => record[kind.replace("-count", "")] > 0);
      const counts = parts.map((kind) => t(`import.${kind}`, { count: record[kind.replace("-count", "")] }));
      return h(
        "div",
        { class: "option", key: `record-${record.id}` },
        h(
          "div",
          { class: "option-text" },
          h("span", {}, record.browser ? sourceName(record) : t("import.from-file")),
          h("p", {}, date(record.date)),
          h("p", {}, counts.join(" · ")),
        ),
        button(t("import.undo"), () => ask("undo", { id: record.id })),
      );
    }),
  ];
}

export function importSection() {
  const { step } = state.import;
  return [
    h("div", { class: "import", key: step.name }, STEPS[step.name](step)),
    step.name === "closed" && past(),
  ];
}
