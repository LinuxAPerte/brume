// Runs the command palette of the web interface, `ui/palette.js`, without a browser. Reads `[{ state, text }]` on the
// standard input, and answers with the groups that each palette shows, and with what each line asks, alone, with Ctrl and
// with Alt.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

import { path } from "./icons.mjs";

let sent = [];
globalThis.window = globalThis;
globalThis.innerHeight = 800;
globalThis.chrome = {
  webview: { postMessage: (message) => sent.push(message), addEventListener() {} },
};
globalThis.document = {
  activeElement: null,
  documentElement: { clientWidth: 1280 },
  getElementById: () => null,
  querySelector: () => null,
  addEventListener() {},
};
globalThis.addEventListener = () => {};
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.ResizeObserver = class {
  observe() {}
};
Object.defineProperty(globalThis, "navigator", { value: { language: "en" } });

const load = (name) => import(new URL(name, pathToFileURL(`${process.argv[2]}/`)));
const { state, view } = await load("bridge.js");
const { palette } = await load("palette.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));
const all = (node, isWanted) =>
  !node.tag ? [] : isWanted(node) ? [node] : node.children.flatMap((child) => all(child, isWanted));
const named = (node, name) => all(node, ({ props }) => props.class?.split(" ").includes(name));

/** A section of the settings and a panel only change what the page shows: said as Brume would ask it. */
function asked(node, event) {
  sent = [];
  view.panel = { name: "palette" };
  view.wantedSection = null;
  node.props.onclick(event);
  if (view.wantedSection) return [{ cmd: "open", panel: "section", data: { section: view.wantedSection } }];
  return view.panel ? [{ cmd: "open", panel: view.panel.name }] : sent;
}

function line(node, panel) {
  const part = (name) => named(node, name).map(text).join("");
  const [drawing] = node.children;
  // The icon of a site is a picture, compared elsewhere.
  const isAction = node.props.key.startsWith("action-") || node.props.key === "typed";
  const shown = {
    icon: isAction ? path(drawing) : node.props.key.split("-")[0],
    title: part("result-text"),
    detail: part("result-place") + part("result-detail"),
    hint: part("result-hint"),
    isCurrent: node.props["aria-selected"],
    asks: [{}, { ctrlKey: true }, { altKey: true }].map((event) => asked(node, event)),
  };
  view.panel = panel;
  return shown;
}

const answers = JSON.parse(readFileSync(0, "utf8")).map(({ state: parts, text: written, current }) => {
  Object.assign(state, { menu: null, question: null, vault: null, bookmarks: [] }, parts);
  const panel = { name: "palette", text: written, current };
  view.panel = panel;
  const [, section] = palette();
  const [field] = all(section, ({ tag }) => tag === "input");
  const groups = named(section, "result-group").map((group) => ({
    title: named(group, "result-title").map(text).join(""),
    lines: named(group, "result").map((node) => line(node, panel)),
  }));
  return { name: field.props["aria-label"], hint: field.props.placeholder, text: field.props.value, groups };
});
process.stdout.write(JSON.stringify(answers));
