// Runs the questions, the notices and the list of the downloads of the web interface without a browser. Reads
// `[{ state, view, what }]` on the standard input, and answers with what each one shows, from top to bottom, and with what
// each of its buttons asks.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

import { outlines } from "./icons.mjs";

let sent = [];
let giving = null;
const box = { left: 0, top: 0, right: 0, bottom: 0, width: 0 };
const element = { getBoundingClientRect: () => box, getClientRects: () => [box], closest: () => element };
const page = { ...element, elements: { silence: { checked: false } } };
globalThis.window = globalThis;
globalThis.innerHeight = 800;
globalThis.chrome = {
  webview: { postMessage: (message) => sent.push(message), addEventListener() {} },
};
globalThis.document = {
  activeElement: null,
  hasFocus: () => false,
  documentElement: { clientWidth: 1280, clientHeight: 700 },
  getElementById: () => page,
  querySelectorAll: () => [giving],
  createElement: () => ({ style: {} }),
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
const clipboard = {
  writeText(copied) {
    sent.push({ copied });
    return Promise.resolve();
  },
};
Object.defineProperty(globalThis, "navigator", { value: { language: "en", clipboard } });

const load = (name) => import(new URL(name, pathToFileURL(`${process.argv[2]}/`)));
const { state, view } = await load("bridge.js");
const { prompt } = await load("prompts.js");
const { blockedWindow, sealedNotice, toast } = await load("notices.js");
const { downloadsPanel } = await load("downloads.js");
const { watchGivingButtons } = await load("giving.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));

function asked(act) {
  sent = [];
  act({});
  // The settings go to their section once they are there.
  if (view.wantedSection) sent.push({ section: view.wantedSection });
  view.wantedSection = null;
  return sent;
}

/** A button that gives waits for a hand: here the time has passed, and the keyboard presses it. */
function give(node) {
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
}

/** What the user wrote, or what was there at first. */
function field(name, { name: key, initial = "", autofocus = false, type }) {
  return { field: name, value: initial, isSecret: type === "password", isFirst: autofocus, key };
}

/** What is shown, one thing after the other. `submit` is what the form around a button asks. */
function shown(node, submit) {
  if (!node.tag) return node === "" ? [] : [{ text: String(node) }];
  const { tag, props = {}, children } = node;
  if (tag === "img") return props.class.includes("is-stroke") ? [{ stroke: /trait-([a-z]+)/.exec(props.src)[1] }] : [];
  if (props.class === "file-check") return checked(node);
  if (tag === "svg") return [{ icon: outlines(node) }];
  if (props.role === "progressbar") return [{ progress: props["aria-valuenow"] }];
  if (tag === "form") submit = () => props.onsubmit({ preventDefault() {}, target: page });
  if (tag === "input") return [field(props["aria-label"], props)];
  if (props.class === "form-field") {
    const [label, input] = children;
    return label.props.for === input.props.id ? [field(text(label), input.props)] : [];
  }
  if (tag === "button") {
    const gives = props["data-gives"] !== undefined;
    const act = props.type === "submit" ? submit : gives ? () => give(node) : props.onclick;
    const about = props.class === "download-text" ? children.map((child) => ({ text: text(child) })) : [];
    const name = props["aria-label"] ?? props.title ?? text(node);
    const isMain = props.class?.includes("is-primary") ?? false;
    return [...about, { button: name, gives, isMain, isFirst: props.autofocus ?? false, asks: asked(act) }];
  }
  if (tag === "label") {
    const input = children.find((child) => child.tag === "input");
    return [{ check: text(node), isChecked: input.props.checked ?? page.elements.silence.checked }];
  }
  const isWritten = ["h2", "p", "span"].includes(tag);
  return isWritten ? [{ text: text(node) }] : children.flatMap((child) => shown(child, submit));
}

/** What is known of a file, and what to do with it. */
function checked(node) {
  if (!node.tag) return [];
  const { tag, props = {}, children } = node;
  if (tag === "dt") return [];
  if (props.class === "option") {
    const [words, control] = children;
    const [name, detail] = words.children.map(text);
    return [{ switch: name, detail, isOn: control.props.checked, isDisabled: control.props.disabled }];
  }
  if (tag === "div" && children[0]?.tag === "dt") {
    const [name, value] = children;
    const isBad = props.class?.includes("is-bad") ?? false;
    const said = value.children.filter((child) => child.tag !== "button").map(text).join("");
    const buttons = value.children.filter((child) => child.tag === "button").flatMap((child) => shown(child));
    return [{ fact: text(name), value: said, isBad }, ...buttons];
  }
  if (tag === "button") {
    const [button] = props.disabled ? [{ button: props["aria-label"] ?? text(node), isDisabled: true }] : shown(node);
    return [{ ...button, isShownAs: text(node), isMain: props.class.includes("is-primary") }];
  }
  if (tag === "img" || tag === "p") return shown(node);
  return children.flatMap(checked);
}

/** The user writes in the fields of a question before a button is used. */
function write(panel, written) {
  const keys = ["text", "user", "password"];
  for (const key of keys) page.elements[key] = { value: "", focus() {} };
  const fields = panel.children.flatMap((child) => shown(child)).filter((item) => item.field !== undefined);
  for (const key of keys) delete page.elements[key];
  for (const [index, { key, value }] of fields.entries()) {
    page.elements[key] = { value: written?.[index] ?? value, focus() {} };
  }
}

/** A panel is drawn behind what closes it. */
function ofPanel([, panel], written) {
  write(panel, written);
  const event = { key: "Escape", preventDefault() {}, stopPropagation() {} };
  const closing = { closing: asked(() => panel.props.onkeydown(event)) };
  const all = panel.children.flatMap((child) => shown(child));
  for (const item of all) delete item.key;
  return [...all, closing];
}

const answers = JSON.parse(readFileSync(0, "utf8")).map(({ state: parts, view: known, what }) => {
  Object.assign(state, parts);
  // The buttons of the last one opened questions.
  Object.assign(view, { file: null, sandbox: null, sharing: null }, known);
  page.elements.silence.checked = known.isSilenced ?? false;
  if (what === "question") return ofPanel(prompt(), known.written);
  if (["downloads", "file", "sandbox"].includes(what)) return ofPanel(downloadsPanel());
  return [sealedNotice(), blockedWindow(), toast()].flatMap((notice) => (notice ? shown(notice) : []));
});
process.stdout.write(JSON.stringify(answers));
