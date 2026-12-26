// Brings to the program the files of its new versions. A request never follows a redirection by itself: the program looks at the
// next address first, and asks for it.
"use strict";

/** Time left to the site to send something more. */
const STILLNESS = 30_000;

/** Who waits for the redirection of an address. A page is not told where it leads. */
const redirected = new Map();

chrome.webRequest.onBeforeRedirect.addListener(
  ({ url, initiator, redirectUrl }) => {
    if (initiator === location.origin) redirected.get(url)?.(redirectUrl);
  },
  { urls: ["https://*/*"], types: ["xmlhttprequest"] },
);

operations.fetch = async ({ id, address, limit }) => {
  const stop = new AbortController();
  const wait = () => setTimeout(() => stop.abort(), STILLNESS);
  let timer = wait();
  const next = new Promise((resolve, reject) => {
    redirected.set(address, resolve);
    stop.signal.addEventListener("abort", reject);
  });
  next.catch(() => {});
  let ended = 0;
  try {
    const response = await fetch(address, {
      cache: "no-store",
      credentials: "omit",
      redirect: "manual",
      signal: stop.signal,
    });
    if (response.type === "opaqueredirect") return post("fetched", { id, moved: await next });
    let size = 0;
    for await (const piece of response.body) {
      clearTimeout(timer);
      timer = wait();
      post("fetched", { id, piece: piece.toBase64() });
      size += piece.length;
      // The program has already refused the last piece.
      if (size > limit) return;
    }
    ended = response.status;
  } catch {
    // Without a whole answer, the status stays 0.
  } finally {
    clearTimeout(timer);
    redirected.delete(address);
  }
  post("fetched", { id, ended });
};
