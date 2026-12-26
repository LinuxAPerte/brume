// Link between the browser and the rules of the engine. This page is never shown.
"use strict";

const browser = window.chrome.webview;
const rules = chrome.declarativeNetRequest;
const post = (event, data) => browser.postMessage({ ...data, event });

const MAX_LIST_SIZE = 20_000_000;
const ASK_PATIENCE = 30_000;
const SEND_PATIENCE = 600_000;

// Priorities above those of the filter lists: choices of the user win.
const REPORTS = 400;
const TURBO = 500;
const SITE_EXCEPTIONS = 1000;
const LINK_CLEANING = 2000;
const HTTPS_ONLY = 3000;

/** With it, a site names who receives reports on its pages. The engine sends them without asking the rules. */
const REPORT_HEADER = "reporting-endpoints";

/** Films wait for a press on these sites. */
async function holdFilms(sites) {
  const known = await chrome.scripting.getRegisteredContentScripts({ ids: ["turbo"] });
  if (known.length) await chrome.scripting.unregisterContentScripts({ ids: ["turbo"] });
  if (!sites.length) return;
  const isAddress = (site) => /^[\d.]+$|^\[/.test(site);
  const matches = sites.flatMap((site) => [`*://${site}/*`, ...(isAddress(site) ? [] : [`*://*.${site}/*`])]);
  await chrome.scripting.registerContentScripts([
    { id: "turbo", matches, js: ["turbo.js"], allFrames: true, runAt: "document_start" },
  ]);
}

async function configure({ blocking, unblocked, turbo, parameters, prefix, httpSites }) {
  // The user wants the pages of the other ones as they are.
  await holdFilms(turbo.filter((site) => !unblocked.includes(site)));

  await rules.updateEnabledRulesets(
    blocking ? { enableRulesetIds: ["filters"] } : { disableRulesetIds: ["filters"] },
  );
  // Just after the extension is loaded, the engine answers before the rules are active.
  for (let tries = 0; (await rules.getEnabledRulesets()).length !== Number(blocking); tries += 1) {
    if (tries === 200) throw new Error("the rules are not applied");
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  const added = [];
  if (blocking) {
    // The older headers, `Report-To` and `NEL`, are read by the engine before any rule: removing them changes nothing.
    // Turning `NetworkErrorLogging` off would close them, but WebView2 158 then becomes several times slower.
    added.push({
      priority: REPORTS,
      action: { type: "modifyHeaders", responseHeaders: [{ header: REPORT_HEADER, operation: "remove" }] },
      // Not only pages: a service worker that gives a page asks for it as another kind of request.
      condition: { resourceTypes: Object.values(rules.ResourceType), responseHeaders: [{ header: REPORT_HEADER }] },
    });
  }
  if (httpSites) {
    // The browser replaces these addresses itself, but the engine asks for the page without waiting
    // for its decision: the request would already have left, with the cookies of the site.
    added.push({
      priority: HTTPS_ONLY,
      action: { type: "block" },
      condition: {
        // Everything except 127.x.x.x, which is this machine. A user name can look like it.
        regexFilter: "^http://(?:[^1]|1[^2]|12[^7]|127[^.]|127\\.[^/]*[a-z@])",
        excludedRequestDomains: ["localhost", "127.0.0.1", "[::1]", ...httpSites],
        resourceTypes: ["main_frame"],
      },
    });
  }
  if (turbo.length) {
    added.push({
      priority: TURBO,
      action: { type: "block" },
      condition: { topDomains: turbo, domainType: "thirdParty", resourceTypes: ["script"] },
    });
  }
  if (unblocked.length) {
    added.push({
      priority: SITE_EXCEPTIONS,
      action: { type: "allowAllRequests" },
      condition: { requestDomains: unblocked, resourceTypes: ["main_frame"] },
    });
    // The first requests of a page can be judged before the engine knows that the page is excepted.
    added.push({
      priority: SITE_EXCEPTIONS,
      action: { type: "allow" },
      condition: { topDomains: unblocked },
    });
  }
  if (parameters.length) {
    // Each rule removes one parameter: the redirected address goes through the rules again. The
    // last parameter leaves with the sign before it, the others with the sign after them.
    const parameter = `${prefix}[^&#=]*(?:=[^&#]*)?`;
    const cleaning = [
      [`^(https?://[^?#]*(?:\\?[^#]*)?)[?&]${parameter}(#.*)?$`, "\\1\\2"],
      [`^(https?://[^?#]*\\?(?:[^#]*&)?)${parameter}&(.*)`, "\\1\\2"],
    ];
    for (const [regexFilter, regexSubstitution] of cleaning) {
      added.push({
        priority: LINK_CLEANING + 1,
        action: { type: "redirect", redirect: { regexSubstitution } },
        condition: { regexFilter, resourceTypes: ["main_frame"] },
      });
    }
    // A rule that matches hides those of lower priority, even when it changes nothing. Each one
    // must therefore only match the addresses that hold its parameter.
    parameters.forEach((name) =>
      added.push({
        priority: LINK_CLEANING,
        action: {
          type: "redirect",
          redirect: { transform: { queryTransform: { removeParams: parameters } } },
        },
        condition: {
          urlFilter: `^${name}=`,
          isUrlFilterCaseSensitive: true,
          resourceTypes: ["main_frame"],
        },
      }),
    );
  }
  const old = await rules.getSessionRules();
  await rules.updateSessionRules({
    removeRuleIds: old.map((rule) => rule.id),
    addRules: added.map((rule, index) => ({ id: index + 1, ...rule })),
  });
}

// One at a time: each configuration replaces the rules that it finds.
let configured = Promise.resolve();

function configureNext(message) {
  const done = configured.then(() => configure(message));
  configured = done.catch(() => {});
  return done.then(() => post("configured"));
}

async function download(name, address) {
  const response = await fetch(address, { cache: "no-store", credentials: "omit" });
  if (!response.ok) throw new Error(`status ${response.status}`);
  const text = await response.text();
  if (text.length > MAX_LIST_SIZE || !text.startsWith("[") && !text.startsWith("!")) {
    throw new Error("not a filter list");
  }
  post("list", { name, text });
  return [...text.matchAll(/^!#include ([\w.-]+\.txt)\s*$/gm)].map((match) => match[1]);
}

// Lists may be made of several files next to the first one.
async function update({ lists }) {
  let failed = 0;
  await Promise.all(
    lists.map(async ({ name, address }) => {
      try {
        const parts = await download(name, address);
        await Promise.all(
          parts.map((part) => download(`${name}-${part}`, new URL(part, address).href)),
        );
      } catch {
        failed += 1;
      }
    }),
  );
  post("updated", { failed });
}

async function hide({ tab, frame, css }) {
  // The page may be gone already.
  await chrome.scripting
    .insertCSS({ target: { tabId: tab, frameIds: [frame] }, css, origin: "USER" })
    .catch(() => {});
}

// The engine opens a list in a window of its own, which the veil cannot take out of the shared screens. With
// this style, it draws the list in the page.
const LIST = "select:not([multiple]):is(:not([size]), [size='0'], [size='1'])";
const LISTS_IN_PAGE = `${LIST}, ${LIST}::picker(select) { appearance: base-select !important }`;

/** In every frame of the page when `frame` is null. */
async function drawLists({ tab, frame, in_page: inPage }) {
  const target = { tabId: tab, ...(frame === null ? { allFrames: true } : { frameIds: [frame] }) };
  const change = inPage ? chrome.scripting.insertCSS : chrome.scripting.removeCSS;
  // The page may be gone already.
  await change({ target, css: LISTS_IN_PAGE, origin: "USER" }).catch(() => {});
}

async function listTabs() {
  const tabs = await chrome.tabs.query({});
  const own = await chrome.tabs.getCurrent();
  post("tabs", { ids: tabs.map((tab) => tab.id).filter((id) => id !== own?.id) });
}

/** Asks a site for the program, which knows what the answer means. */
async function ask({ id, address, key }, body) {
  let answer = { status: 0, text: "" };
  try {
    const response = await fetch(address, {
      method: body ? "POST" : "GET",
      body,
      headers: { "x-apikey": key },
      cache: "no-store",
      credentials: "omit",
      // Another site would receive the key.
      redirect: "error",
      signal: AbortSignal.timeout(body ? SEND_PATIENCE : ASK_PATIENCE),
    });
    answer = { status: response.status, text: await response.text() };
  } catch {
    // Without an answer, the status stays 0.
  }
  post("answer", { id, ...answer });
}

const operations = {
  ask: (message) => ask(message),
  configure: configureNext,
  update,
  hide,
  lists: drawLists,
  look: lookAt,
  "read-fields": readFields,
  tabs: listTabs,
};

browser.addEventListener("message", ({ data }) => {
  operations[data.op](data).catch((error) => post("error", { op: data.op, text: String(error) }));
});

// The browser asks for the tabs when it opens one. The number of a window opened by a page goes away later,
// when the window is shown.
for (const change of [chrome.tabs.onDetached, chrome.tabs.onRemoved, chrome.tabs.onReplaced]) {
  change.addListener(() => listTabs());
}

// A file that the user sends.
browser.addEventListener("sharedbufferreceived", (event) => {
  const buffer = event.getBuffer();
  const body = new FormData();
  body.append("file", new Blob([buffer]), "file");
  browser.releaseBuffer(buffer);
  ask(event.additionalData, body);
});

chrome.runtime.onMessage.addListener((message, sender) => {
  const { event, ...data } = message;
  const name = ["typed", "sent", "worked"].includes(event) ? event : "elements";
  if (sender.tab) post(name, { ...data, tab: sender.tab.id, frame: sender.frameId });
});

// Origins of the page of each tab and of the one before it.
const origins = new Map();

chrome.webNavigation.onCommitted.addListener(({ tabId, frameId, url }) => {
  if (frameId === 0) {
    origins.set(tabId, { former: origins.get(tabId)?.current, current: new URL(url).origin });
  }
});
chrome.tabs.onRemoved.addListener((tabId) => origins.delete(tabId));

/**
 * The first requests of a page can be announced before the page itself, as if they came from the
 * previous one. Only the origin tells them apart, when it is not the same.
 */
function isEarly({ tabId, initiator }) {
  const { former, current } = origins.get(tabId) ?? {};
  return initiator === current && initiator !== former;
}

// Pages can cause hundreds of these events in a moment: they are sent in groups.
let stopped = [];

async function report() {
  const requests = stopped;
  stopped = [];
  const tabs = new Set(requests.map(({ request }) => request.tabId));
  const frames = await Promise.all(
    [...tabs].map((tabId) => chrome.webNavigation.getAllFrames({ tabId }).catch(() => null)),
  );
  const documents = new Set(frames.flatMap((list) => list ?? []).map((frame) => frame.documentId));
  // What a page asked for does not count once another one took its place.
  const isCurrent = ({ request }) =>
    documents.has(request.documentId) ||
    documents.has(request.parentDocumentId) ||
    isEarly(request);
  const current = requests.filter(isCurrent).map((stop) => describe(stop, false));
  if (current.length) post("blocked", { requests: current });
}

function describe({ request, rule }, page) {
  return { tab: request.tabId, rule, address: request.url, page };
}

rules.onRuleMatchedDebug.addListener(({ request, rule }) => {
  if (rule.rulesetId !== "filters") return;
  const stop = { request, rule: rule.ruleId };
  if (request.type === "main_frame") {
    // The user waits for the explanation. A timer of this hidden page can be a second late.
    post("blocked", { requests: [describe(stop, true)] });
    return;
  }
  if (!stopped.length) setTimeout(report, 100);
  stopped.push(stop);
});

/**
 * What a page prepares in advance goes around the rules: connections, names, and whole pages of other sites. A
 * connection alone tells a tracker the address of the user. The engine has one setting for all of them.
 */
async function prepareNothing() {
  await chrome.privacy?.network?.networkPredictionEnabled?.set({ value: false });
}

/** Milliseconds left to the setting. No page opens before the end: an answer that never comes must not hold them. */
const SETTING_DELAY = 2000;

Promise.race([prepareNothing(), new Promise((resolve) => setTimeout(resolve, SETTING_DELAY))])
  .catch((error) => console.error(error))
  .then(() => post("ready"));
