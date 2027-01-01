// Draws descriptions of elements and only touches what changed, so that the keyboard focus, the
// text being typed and the animations survive a new drawing.

const SVG = "http://www.w3.org/2000/svg";

/** What each element currently shows: `{ id, node, dom }` for each child. */
const drawn = new WeakMap();

/** Describes an element. Children may be nested lists; empty values are ignored. */
export function h(tag, props, ...children) {
  const isShown = (child) => child != null && typeof child !== "boolean";
  return { tag, props: props ?? {}, children: children.flat(Infinity).filter(isShown) };
}

/** Makes `parent` show `nodes`. */
export function render(parent, nodes) {
  const before = new Map((drawn.get(parent) ?? []).map((item) => [item.id, item]));
  const counts = new Map();
  const after = nodes.map((node) => {
    const id = identity(node, counts);
    const known = before.get(id);
    before.delete(id);
    return known ? update(known, node) : create(id, node);
  });
  for (const { dom } of before.values()) dom.remove();
  after.forEach(({ dom }, index) => {
    if (parent.childNodes[index] !== dom) parent.insertBefore(dom, parent.childNodes[index] ?? null);
  });
  drawn.set(parent, after);
}

/** Elements without a key are recognised by their type and rank. */
function identity(node, counts) {
  const tag = node.tag ?? "text";
  if (node.props?.key != null) return `${tag}#${node.props.key}`;
  const rank = counts.get(tag) ?? 0;
  counts.set(tag, rank + 1);
  return `${tag}:${rank}`;
}

function create(id, node) {
  if (!node.tag) return { id, node, dom: document.createTextNode(node) };
  const isDrawing = ["svg", "path", "use"].includes(node.tag);
  const dom = isDrawing ? document.createElementNS(SVG, node.tag) : document.createElement(node.tag);
  const item = { id, node, dom };
  for (const name in node.props) set(item, name, node.props[name]);
  render(dom, node.children);
  // First text of a field that the user then owns.
  if (node.props.initial != null) dom.value = node.props.initial;
  if (node.props.autofocus) {
    queueMicrotask(() => {
      // Its content comes first.
      if (dom.contains(document.activeElement)) return;
      dom.focus();
      dom.select?.();
    });
  }
  return item;
}

function update(item, node) {
  const { node: old, dom } = item;
  item.node = node;
  if (!node.tag) {
    if (dom.data !== String(node)) dom.data = node;
    return item;
  }
  for (const name in old.props) if (!(name in node.props)) set(item, name, null, old.props[name]);
  for (const name in node.props) {
    const value = node.props[name];
    // Fields change by themselves when the user types.
    if (value !== old.props[name] || name === "value" || name === "checked") set(item, name, value, old.props[name]);
  }
  if (node.children.length || old.children.length) render(dom, node.children);
  return item;
}

function set(item, name, value, former) {
  const { dom } = item;
  if (name === "key" || name === "autofocus" || name === "initial") return;
  if (name.startsWith("on")) {
    // The answers are new at each drawing: the element asks for the one of the moment, and is only touched when it gets its
    // first one or loses it. An answer of `false` would take the key or the press away from the element.
    if (Boolean(value) !== Boolean(former)) dom[name] = value ? (event) => void item.node.props[name](event) : null;
  } else if (name === "value" || name === "checked") {
    if (dom[name] !== value) dom[name] = value;
  } else if (name === "vars") {
    for (const key in value) if (value[key] !== former?.[key]) dom.style.setProperty(key, value[key]);
  } else if (value == null || (value === false && !name.startsWith("aria-"))) {
    dom.removeAttribute(name);
  } else dom.setAttribute(name, value === true && !name.startsWith("aria-") ? "" : value);
}
