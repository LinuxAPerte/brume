// The drawings that `ui/icons/index.js` names, read from their files.

import { readFileSync } from "node:fs";

/** The outlines of the half strong cells of an icon, then of the full ones. */
export function outlines(icon) {
  const name = icon.children[0].props.href.replace("#cell-", "");
  const read = (one) => readFileSync(`${process.argv[2]}/icons/pixel/${one}.txt`, "utf8").replaceAll("\r\n", "\n");
  const drawing = read(name);
  const rows = (drawing.startsWith("= ") ? read(drawing.slice(2).trim()) : drawing).trimEnd().split("\n");
  const outline = (cell) =>
    rows
      .flatMap((row, y) =>
        [...row.matchAll(new RegExp(`\\${cell}+`, "g"))].map(({ index, 0: { length } }) => `M${index} ${y}h${length}v1h-${length}z`),
      )
      .join("");
  return [outline("+"), outline("#")];
}
