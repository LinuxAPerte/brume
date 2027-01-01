// Runs the menus of the web interface, `ui/menus.js`, without a browser. Reads `[{ state, menu }]` on the standard
// input, and answers with the lines of each menu: their text, their keys, whether they answer, and what each one asks.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { path } from "./icons.mjs";

let sent = [];
const place = { right: 0, bottom: 0 };
const button = { getBoundingClientRect: () => place, closest: () => button };
globalThis.window = globalThis;
globalThis.innerHeight = 800;
globalThis.chrome = {
  webview: { postMessage: (message) => sent.push(message), addEventListener() {} },
};
globalThis.ResizeObserver = class {
  observe() {}
};
globalThis.document = {
  activeElement: null,
  documentElement: { clientHeight: 700 },
  getElementById: () => button,
  createElement: () => ({ style: {} }),
  addEventListener() {},
};
globalThis.addEventListener = () => {};
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
Object.defineProperty(globalThis, "navigator", {
  value: {
    language: "en",
    clipboard: {
      writeText: (text) => {
        sent.push({ cmd: "copy", text });
        return Promise.resolve();
      },
    },
  },
});

const load = (name) => import(new URL(name, pathToFileURL(`${process.argv[2]}/`)));
const { state, view } = await load("bridge.js");
const menus = await load("menus.js");
const { tabMenu } = await load("tab-menu.js");

const text = (node) => (node.tag ? node.children.map(text).join("") : String(node));
const find = (node, tag) => node.children.filter((child) => child.tag === tag);

/** What a press asks. A panel is opened by the interface itself, without a word to the browser. */
function press(node) {
  const { panel } = view;
  sent = [];
  node.props.onclick({});
  const asked = sent;
  if (view.panel && view.panel !== panel) {
    const { name, ...data } = view.panel;
    asked.push({ cmd: "open", panel: name, data });
  }
  view.panel = panel;
  return asked;
}

/** The drawing of a line, or the colour of a group. */
const sign = (node) => (node.props["data-colour"] === undefined ? path(node) : node.props["data-colour"]);

/** A line that opens other ones, seen open. */
function branch(node) {
  const [button] = find(node, "button");
  const label = text(find(button, "span")[0]);
  view.branch = { name: label, panel: view.panel, side: "is-after", up: 0 };
  const shown = tabMenu().find((one) => one.props.role === "menu");
  const open = shown.children.find((one) => one.props.class === "menu-branch");
  view.branch = null;
  const inside = open.children.find((one) => one.props?.role === "menu").children.map(line);
  return { kind: "item", label, sign: sign(button.children[0]), keys: "", isDisabled: false, asked: [], inside };
}

function line(node) {
  if (node.tag === "hr") return { kind: "rule" };
  if (node.props.class === "menu-branch") return branch(node);
  if (node.props.class === "menu-row") {
    const buttons = find(node, "button");
    return {
      kind: "zoom",
      label: text(buttons[1]),
      isDisabled: buttons[1].props.disabled,
      asked: buttons.map(press),
    };
  }
  return {
    kind: "item",
    label: text(find(node, "span").at(-1)),
    sign: sign(node.children[0]),
    inside: [],
    keys: find(node, "kbd").map(text).join(""),
    isDisabled: node.props.disabled,
    asked: press(node),
  };
}

const answers = JSON.parse(readFileSync(0, "utf8")).map(({ state: parts, menu }) => {
  Object.assign(state, { page: { site: "sea.test" } }, parts);
  view.panel = menu;
  const shown = {
    main: menus.mainMenu,
    "tab-menu": tabMenu,
    "bookmark-menu": menus.bookmarkMenu,
    page: menus.pageMenu,
  }[menu.name]();
  return shown ? shown.find((node) => node.props.role === "menu").children.map(line) : [];
});
process.stdout.write(JSON.stringify(answers));
