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
    return { id, node, dom: known ? update(known, node) : create(node) };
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

function create(node) {
  if (!node.tag) return document.createTextNode(node);
  const isDrawing = ["svg", "path", "use"].includes(node.tag);
  const dom = isDrawing ? document.createElementNS(SVG, node.tag) : document.createElement(node.tag);
  for (const [name, value] of Object.entries(node.props)) set(dom, name, value);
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
  return dom;
}

function update({ node: old, dom }, node) {
  if (!node.tag) {
    if (dom.data !== String(node)) dom.data = node;
    return dom;
  }
  for (const name of Object.keys(old.props)) if (!(name in node.props)) set(dom, name, null);
  for (const [name, value] of Object.entries(node.props)) {
    // Fields change by themselves when the user types.
    if (value !== old.props[name] || name === "value" || name === "checked") set(dom, name, value);
  }
  render(dom, node.children);
  return dom;
}

function set(dom, name, value) {
  if (name === "key" || name === "autofocus" || name === "initial") return;
  // An answer of `false` would take the key or the press away from the element.
  if (name.startsWith("on")) dom[name] = value && ((event) => void value(event));
  else if (name === "value" || name === "checked") {
    if (dom[name] !== value) dom[name] = value;
  } else if (name === "vars") {
    for (const [key, setting] of Object.entries(value ?? {})) dom.style.setProperty(key, setting);
  } else if (value == null || (value === false && !name.startsWith("aria-"))) {
    dom.removeAttribute(name);
  } else dom.setAttribute(name, value === true && !name.startsWith("aria-") ? "" : value);
}
