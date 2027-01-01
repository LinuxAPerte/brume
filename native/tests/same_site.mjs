// Runs the panel of the site of the web interface, `ui/site.js`, without a browser. Reads `[{ page, settings }]` on the
// standard input, and answers with what each panel shows, from top to bottom, and with what each control asks.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

import { outlines } from "./icons.mjs";

let sent = [];
const box = { left: 0, top: 0, right: 0, bottom: 0, width: 0 };
const element = { getBoundingClientRect: () => box, getClientRects: () => [box], closest: () => element };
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

const load = (name) => import(new URL(name, pathToFileURL(`${process.argv[2]}/`)));
const { state } = await load("bridge.js");
const { sitePanel } = await load("site.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));
const isPart = (node, name) => node.props?.class?.split(" ").includes(name);
const find = (node, isWanted) =>
  node.tag ? (isWanted(node) ? [node] : node.children.flatMap((child) => find(child, isWanted))) : [];

function asked(act) {
  sent = [];
  act();
  return sent;
}

function control(input, name, detail) {
  const { checked = false, disabled = false, onchange } = input.props;
  const asks = disabled ? [] : asked(() => onchange({ target: { checked: !checked } }));
  return { switch: name, detail, isOn: checked, isEnabled: !disabled, asks };
}

function shown(node) {
  if (!node.tag) return [{ text: String(node) }];
  const { tag, children } = node;
  if (tag === "svg") return [{ icon: outlines(node) }];
  if (isPart(node, "option")) {
    const [input] = find(node, (part) => part.tag === "input");
    const [label] = find(node, (part) => part.tag === "label" && part.props.for === input.props.id);
    const [detail] = find(node, (part) => part.tag === "p");
    return [control(input, text(label), text(detail))];
  }
  if (isPart(node, "permission")) {
    const [icon, name, input, button] = children;
    const forget = { button: text(button), asks: asked(button.props.onclick) };
    return [...shown(icon), ...shown(name), control(input, input.props["aria-label"], ""), forget];
  }
  if (tag === "summary") return [{ button: text(node), asks: [] }];
  if (tag === "li") return [{ host: text(children[0]), count: text(children[1]) }];
  return ["h2", "h3", "p", "strong", "span"].includes(tag) ? [{ text: text(node) }] : children.flatMap(shown);
}

const answers = JSON.parse(readFileSync(0, "utf8")).map((parts) => {
  Object.assign(state, parts);
  const [, panel] = sitePanel();
  return [{ isDocked: !isPart(panel, "is-centred") }, ...panel.children.flatMap(shown)];
});
process.stdout.write(JSON.stringify(answers));
