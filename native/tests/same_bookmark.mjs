// Runs the form of a bookmark of the web interface, `ui/bookmark.js`, without a browser. Reads `[{ state, chosen, written }]`
// on the standard input, and answers with what each form says and with what each of its buttons asks.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

let sent = [];
const place = { left: 0, right: 0, width: 0, bottom: 0 };
const element = { getBoundingClientRect: () => place, getClientRects: () => [place], closest: () => element };
globalThis.window = globalThis;
globalThis.innerHeight = 800;
globalThis.chrome = {
  webview: { postMessage: (message) => sent.push(message), addEventListener() {} },
};
globalThis.document = {
  activeElement: null,
  documentElement: { clientWidth: 1280 },
  getElementById: () => element,
  addEventListener() {},
};
globalThis.addEventListener = () => {};
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
Object.defineProperty(globalThis, "navigator", { value: { language: "en" } });
// What the user wrote, as the browser gives it to the form.
globalThis.FormData = class {
  constructor(written) {
    return Object.entries(written);
  }
};

const load = (name) => import(new URL(name, pathToFileURL(`${process.argv[2]}/`)));
const { state, view } = await load("bridge.js");
const { bookmarkPanel } = await load("bookmark.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));
const all = (node, tag) =>
  node.tag ? [...(node.tag === tag ? [node] : []), ...node.children.flatMap((child) => all(child, tag))] : [];

/** What a gesture asks, and whether the form is still there. */
function use(gesture, panel) {
  view.panel = panel;
  sent = [];
  gesture();
  return { asked: sent, isOpen: view.panel !== null };
}

function form({ state: parts, chosen, written }) {
  Object.assign(state, parts);
  const panel = { name: "bookmark", ...(chosen && { bookmark: chosen }) };
  view.panel = panel;
  const section = bookmarkPanel()?.find((node) => node.tag === "section");
  if (!section) return null;
  const [form] = all(section, "form");
  const inputs = all(form, "input");
  const texts = Object.fromEntries(inputs.map(({ props }) => [props.name, written[props.name] ?? props.initial]));
  // The browser itself refuses a field that must not be empty.
  const isWhole = inputs.every(({ props }) => !props.required || texts[props.name]);
  const submit = () => isWhole && form.props.onsubmit({ preventDefault() {}, target: texts });
  return {
    label: section.props["aria-label"],
    title: text(all(form, "h2")[0]),
    isCentred: section.props.class.includes("is-centred"),
    fields: inputs.map(({ props }) => ({
      label: text(all(form, "label").find((label) => label.props.for === props.id)),
      value: props.initial,
      hint: props.placeholder ?? "",
    })),
    folders: all(form, "option").map((option) => option.props.value),
    buttons: all(form, "button").map((button) => ({
      name: text(button),
      ...use(button.props.type === "submit" ? submit : () => button.props.onclick({}), panel),
    })),
  };
}

process.stdout.write(JSON.stringify(JSON.parse(readFileSync(0, "utf8")).map(form)));
