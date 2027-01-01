// The article of a page, for the browser to draw it itself.
"use strict";

const WIDEST = 1600;
/** Pages change their address before they show what is there. */
const SETTLING = 1500;

async function lookForArticle(tab) {
  const [{ result }] = await chrome.scripting.executeScript({ target: { tabId: tab }, func: hasArticle });
  post("readable", { tab, isReadable: result === true });
}

for (const [event, delay] of [
  ["onDOMContentLoaded", 300],
  ["onCompleted", 0],
  ["onHistoryStateUpdated", SETTLING],
]) {
  chrome.webNavigation[event].addListener(
    // The page may be gone already, or refuse.
    ({ tabId, frameId }) => frameId === 0 && setTimeout(() => lookForArticle(tabId).catch(() => {}), delay),
    { url: [{ schemes: ["http", "https"] }] },
  );
}

const base64 = async (blob) => {
  const reader = new FileReader();
  const read = new Promise((done) => (reader.onload = done));
  reader.readAsDataURL(blob);
  await read;
  return reader.result.split(",")[1];
};

/** Drawn again here, so that the browser never reads the file of a site. */
async function drawn({ kind, content }) {
  const image = new Image();
  // `decode` waits for a frame, and this page never has one.
  const loaded = new Promise((done, fail) => Object.assign(image, { onload: done, onerror: fail }));
  image.src = `data:${kind};base64,${content}`;
  await loaded;
  const scale = Math.min(1, WIDEST / image.naturalWidth);
  const canvas = new OffscreenCanvas(Math.round(image.naturalWidth * scale), Math.round(image.naturalHeight * scale));
  const context = canvas.getContext("2d");
  context.fillStyle = "white";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  return base64(await canvas.convertToBlob({ type: "image/jpeg", quality: 0.85 }));
}

async function readArticle({ tab, turn }) {
  const files = ["readability.js", "article.js"];
  const read = chrome.scripting.executeScript({ target: { tabId: tab }, files });
  post("article", { tab, turn, article: await read.then(([{ result }]) => result, () => null) });
}

async function drawPictures({ tab, turn, pictures }) {
  const draw = (picture) => picture && drawn(picture).catch(() => null);
  post("pictures", { tab, turn, pictures: await Promise.all(pictures.map(draw)) });
}
