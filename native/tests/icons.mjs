// The drawings that `ui/icons/index.js` names, read from their files.

import { existsSync, readFileSync } from "node:fs";

/** The path of an icon of the simple style. */
export function path(icon) {
  const name = icon.children[0].props.href.replace("#icon-", "");
  const file = (one) => `${process.argv[2]}/icons/simple/${one}`;
  // Two names can share a drawing.
  const other = existsSync(file(`${name}.txt`)) && readFileSync(file(`${name}.txt`), "utf8").slice(2).trim();
  return / d="([^"]+)"/.exec(readFileSync(file(`${other || name}.svg`), "utf8"))[1];
}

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
