// Pages that still talk to their site while nobody looks at them. Loaded by the hidden page of the extension.
"use strict";

/** Requests without their end yet, by number. */
const requests = new Map();
/** Pages that listen to their site: `{ tab, page }`. The engine does not say when they stop. */
const listeners = new Set();

const isSending = (tab) => [...requests.values()].some((request) => request.tab === tab);
const isListening = (tab) => [...listeners].some((listener) => listener.tab === tab);

/** Images, films and measures can take their time: nobody would miss them. */
const TALKS = { urls: ["<all_urls>"], types: ["xmlhttprequest", "websocket"] };

chrome.webRequest.onBeforeRequest.addListener(({ requestId, tabId, documentId, type }) => {
  const request = { tab: tabId, page: documentId };
  if (type === "websocket") listeners.add(request);
  else requests.set(requestId, request);
}, TALKS);

chrome.webRequest.onResponseStarted.addListener(
  ({ requestId, responseHeaders }) => {
    const kind = responseHeaders.find(({ name }) => name.toLowerCase() === "content-type")?.value;
    const request = requests.get(requestId);
    if (!request || !kind?.startsWith("text/event-stream")) return;
    requests.delete(requestId);
    listeners.add(request);
  },
  TALKS,
  ["responseHeaders"],
);

for (const end of [chrome.webRequest.onCompleted, chrome.webRequest.onErrorOccurred]) {
  end.addListener(({ requestId }) => requests.delete(requestId), TALKS);
}

function forget(isGone) {
  for (const [id, request] of requests) if (isGone(request)) requests.delete(id);
  for (const listener of listeners) if (isGone(listener)) listeners.delete(listener);
}

chrome.webNavigation.onCommitted.addListener(({ tabId, frameId, documentId }) => {
  if (frameId === 0) forget(({ tab, page }) => tab === tabId && page !== documentId);
});
chrome.tabs.onRemoved.addListener((tabId) => forget(({ tab }) => tab === tabId));
