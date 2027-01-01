// Runs the panel of the saved passwords of the web interface, `ui/vault.js`, without a browser. Reads `[{ page, vault, settings }]`
// on the standard input, and answers with what each panel shows, and with what each account asks. The answer is empty for a page
// without an account: the button of the panel is not there.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

import { outlines } from "./icons.mjs";

let sent = [];
let giving = null;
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
  querySelectorAll: () => [giving],
  addEventListener() {},
};
globalThis.addEventListener = () => {};
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.requestAnimationFrame = (then) => then();
/** What a key asks for comes a moment later: `give` does it at the end. */
let later = [];
globalThis.setTimeout = (then) => later.push(then);
globalThis.ResizeObserver = class {
  observe() {}
};
Object.defineProperty(globalThis, "navigator", { value: { language: "en" } });

const load = (name) => import(new URL(name, pathToFileURL(`${process.argv[2]}/`)));
const { state, view } = await load("bridge.js");
const { loginsHere, loginsPanel } = await load("vault.js");
const { watchGivingButtons } = await load("giving.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));

/** The button waits for a hand: here the time has passed, and the keyboard presses it. */
function asked(node) {
  sent = [];
  view.panel = { name: "logins" };
  giving = {
    ...{ offsetLeft: 0, offsetTop: 0, offsetWidth: 1, offsetParent: null, disabled: false, textContent: "" },
    dataset: { gives: node.props["data-gives"] },
    setAttribute() {},
    closest: () => null,
    isConnected: true,
  };
  watchGivingButtons();
  later = [];
  node.props.onclick({ currentTarget: giving, detail: 0, timeStamp: performance.now() + 60_000 });
  later.forEach((then) => then());
  return { asks: sent, isOpen: view.panel !== null };
}

function shown(node) {
  const { tag, children, props } = node;
  if (tag === "button") {
    const [icon, name] = children;
    const waits = props["data-gives"] !== undefined;
    return [{ icon: outlines(icon) }, { account: name, waits, ...asked(node) }];
  }
  return ["h2", "p"].includes(tag) ? [{ text: text(node) }] : children.flatMap(shown);
}

const answers = JSON.parse(readFileSync(0, "utf8")).map((parts) => {
  Object.assign(state, parts);
  if (loginsHere().length === 0) return [];
  const [, panel] = loginsPanel();
  return panel.children.flatMap(shown);
});
process.stdout.write(JSON.stringify(answers));
