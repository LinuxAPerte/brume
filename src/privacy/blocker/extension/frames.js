// What the browser asks to the frames of a page. Loaded by the hidden page of the extension.
"use strict";

/** Tells whether a page can be stopped. Without an answer, the browser leaves it alone. */
async function lookAt({ tab, turn }) {
  const target = { tabId: tab, allFrames: true };
  // Without this function, the frame was there before the extension: nothing is known about it.
  const func = () => globalThis.look?.();
  const frames = await chrome.scripting
    .executeScript({ target, func, injectImmediately: true })
    .catch(() => []);
  const main = frames.find((frame) => frame.frameId === 0)?.result;
  if (!main) return post("unseen", { tab, turn });
  const isBusy = isSending(tab) || frames.some(({ result }) => result?.isBusy ?? true);
  const isTyped = frames.some(({ result }) => result?.isTyped);
  const draws = frames.some(({ result }) => result?.draws ?? true);
  const quiet = Math.min(...frames.map(({ result }) => result?.quiet ?? 0));
  const isUnique =
    isListening(tab) || (await hasSilentFrame(tab, frames)) || frames.some(({ result }) => result?.isUnique ?? true);
  post("seen", { tab, turn, ...main, isBusy, isTyped, draws, quiet, isUnique });
}

/** The engine does not let the extension into every frame. The ones that failed to open hold nothing. */
async function hasSilentFrame(tab, answers) {
  const answered = new Set(answers.map((answer) => answer.frameId));
  const frames = (await chrome.webNavigation.getAllFrames({ tabId: tab }).catch(() => null)) ?? [];
  return frames.some((frame) => !frame.errorOccurred && !answered.has(frame.frameId));
}

/** Asks the frames of a tab what is typed now: a request of the page waits for the answer. */
async function readFields({ id, tab, frames }) {
  const answers = await Promise.all(
    frames.map(async (frame) => {
      // The frame may be gone.
      const answer = await chrome.tabs.sendMessage(tab, "typed", { frameId: frame }).catch(() => null);
      loseClick();
      return answer && { frame, ...answer };
    }),
  );
  post("fields", { id, tab, frames: answers.filter(Boolean) });
}

/**
 * The pages that were open before the extension have no scripts, or those of the one before it, which nobody hears.
 * What the user did there until now is not known: such a page is never closed to save memory.
 */
async function joinOpenPages() {
  const files = chrome.runtime.getManifest().content_scripts[0].js;
  const join = async ({ id }) => {
    const func = () => (globalThis.isLate = !globalThis.look);
    const frames = await chrome.scripting.executeScript({
      target: { tabId: id, allFrames: true },
      func,
      injectImmediately: true,
    });
    const documentIds = frames.filter(({ result }) => result).map(({ documentId }) => documentId);
    if (!documentIds.length) return;
    await chrome.scripting.executeScript({ target: { tabId: id, documentIds }, files, injectImmediately: true });
  };
  const pages = await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] });
  // A page can be gone, or refuse.
  await Promise.allSettled(pages.map(join));
}
joinOpenPages();
