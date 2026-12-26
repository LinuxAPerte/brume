// The icons, which `build/symbols.rs` puts in the page: each style has its own under the same names.

import { h } from "../dom.js";
import { isSimple } from "../look.js";

export function icon(name, extra = "") {
  const set = isSimple() ? "icon" : "cell";
  return h("svg", { class: `icon ${extra}`, "aria-hidden": "true", key: `icon-${name}` }, h("use", { href: `#${set}-${name}` }));
}
