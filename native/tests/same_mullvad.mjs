// Runs the panel of the Mullvad mode of the web interface, `ui/mullvad.js`, without a browser. Reads
// `[{ settings, proxy, probing }]` on the standard input, and answers with what each panel shows, with what each control asks
// and leaves behind it, and with what an answer of the proxy does.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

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
const { state, view } = await load("bridge.js");
const { mullvadPanel, setProbe } = await load("mullvad.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));
const find = (node, tag) => (node.tag === tag ? node : (node.children ?? []).map((child) => find(child, tag)).find(Boolean));

/** Every control starts from the same state. */
function done(probing, act) {
  sent = [];
  view.probing = probing;
  act();
  const after = { asks: sent, probing: view.probing ?? null };
  view.probing = probing;
  return after;
}

function shown(node, probing) {
  if (!node.tag) return [];
  const { tag, children, props } = node;
  if (tag === "button") {
    const isPrimary = props.class.includes("is-primary");
    return [{ button: text(node), isPrimary, ...done(probing, () => props.onclick()) }];
  }
  if (tag === "input") {
    const press = () => props.onchange({ target: { checked: !props.checked } });
    return [{ isOn: props.checked, ...done(probing, press) }];
  }
  return ["label", "p"].includes(tag) ? [{ text: text(node) }] : children.flatMap((child) => shown(child, probing));
}

const answers = JSON.parse(readFileSync(0, "utf8")).map(({ probing, ...parts }) => {
  Object.assign(state, parts);
  view.probing = probing;
  const [, panel] = mullvadPanel();
  const probes = [true, false].map((reachable) => done(probing, () => setProbe({ reachable })));
  if (!find(panel, "input")) throw new Error("no switch");
  return [...panel.children.flatMap((child) => shown(child, probing)), ...probes];
});
process.stdout.write(JSON.stringify(answers));
