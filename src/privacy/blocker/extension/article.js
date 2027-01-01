// Gives the article of a page as texts and addresses of pictures, never as its code. Runs after `readability.js`, on a
// copy of the page and apart from its scripts.
"use strict";

(() => {
  const MAX_BLOCKS = 3000;
  const MAX_TEXT = 1_000_000;
  const MAX_PICTURES = 12;
  const KINDS = {
    H1: "title",
    H2: "title",
    H3: "subtitle",
    H4: "subtitle",
    H5: "subtitle",
    H6: "subtitle",
    LI: "item",
    PRE: "code",
    FIGCAPTION: "caption",
  };
  const INLINE = new Set("A ABBR B BDI BDO CITE CODE DATA DEL DFN EM FONT I INS KBD LABEL MARK Q S SAMP SMALL SPAN STRONG SUB SUP TIME U VAR WBR".split(" "));

  // The copy does not know what the pictures became.
  const shown = new Map([...document.images].map((image) => [image.src, image]));
  const article = new Readability(document.cloneNode(true), { serializer: (element) => element }).parse();
  if (!article) return null;

  const blocks = [];
  let block = null;
  let left = MAX_TEXT;
  let pictures = 0;
  /** Of the numbered item that starts. */
  let number;

  const isBlank = ({ runs }) => runs.every(({ text }) => !text.trim());
  const end = () => {
    if (block && !isBlank(block)) blocks.push(block);
    block = null;
  };

  function addText(text, { kind, isCode, ...style }) {
    const clean = isCode ? text : text.replace(/\s+/g, " ");
    if (!clean || left <= 0) return;
    if (!block && !clean.trim()) return;
    if (!block) {
      block = { kind, number, runs: [] };
      number = undefined;
    }
    block.runs.push({ ...style, text: clean.slice(0, left) });
    left -= clean.length;
  }

  function addPicture(image) {
    const { naturalWidth: width, naturalHeight: height, currentSrc } = shown.get(image.src) ?? {};
    if (pictures >= MAX_PICTURES || !(width >= 200 && height >= 100)) return;
    end();
    pictures++;
    blocks.push({ kind: "picture", runs: [{ text: image.alt }], address: currentSrc, width, height });
  }

  function walk(node, around) {
    if (blocks.length >= MAX_BLOCKS) return;
    if (node.nodeType === Node.TEXT_NODE) return addText(node.data, around);
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const { tagName } = node;
    if (tagName === "IMG") return addPicture(node);
    if (tagName === "BR") return block?.runs.push({ text: "\n" });
    if (INLINE.has(tagName)) {
      const inside = { ...around };
      if (tagName === "A") inside.link = node.href;
      if (tagName === "B" || tagName === "STRONG") inside.isBold = true;
      if (tagName === "I" || tagName === "EM" || tagName === "CITE") inside.isSlanted = true;
      for (const child of node.childNodes) walk(child, inside);
      return;
    }
    end();
    const kind = KINDS[tagName] ?? (tagName === "BLOCKQUOTE" ? "quote" : around.kind);
    if (tagName === "LI") number = node.parentNode.tagName === "OL" ? [...node.parentNode.children].indexOf(node) + 1 : undefined;
    for (const child of node.childNodes) {
      walk(child, { kind, isCode: around.isCode || tagName === "PRE" });
      // The cells of a line of a table.
      if (tagName === "TR") addText(" ", { kind });
    }
    if (tagName !== "TD" && tagName !== "TH") end();
  }

  walk(article.content, { kind: "text" });
  end();
  return {
    title: article.title ?? "",
    author: article.byline ?? "",
    site: article.siteName ?? "",
    language: article.lang ?? "",
    isRightToLeft: article.dir === "rtl",
    blocks,
  };
})();
