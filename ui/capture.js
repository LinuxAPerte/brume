// The picture of the page: what the user sees or the whole page, and the part of it that they draw a frame around.

import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { closePanel, popover } from "./panels.js";
import { button, progress } from "./parts.js";
import { choice } from "./settings/rows.js";

/** In the points of the picture. A frame under this size is a press that moved a little. */
const SMALLEST = 8;
const STEP = 10;

const picture = () => document.querySelector(".capture-picture img");
const limit = (value, most) => Math.round(Math.min(Math.max(value, 0), most));

/** Between two corners, inside the picture. */
function between(from, to) {
  const { naturalWidth, naturalHeight } = picture();
  const [left, right] = [from.x, to.x].map((x) => limit(x, naturalWidth)).sort((a, b) => a - b);
  const [top, bottom] = [from.y, to.y].map((y) => limit(y, naturalHeight)).sort((a, b) => a - b);
  return { left, top, width: right - left, height: bottom - top };
}

function draw(event) {
  if (event.button !== 0) return;
  const point = ({ clientX, clientY }) => {
    const box = picture().getBoundingClientRect();
    const scale = picture().naturalWidth / box.width;
    return { x: (clientX - box.left) * scale, y: (clientY - box.top) * scale };
  };
  const from = point(event);
  const place = event.currentTarget;
  const move = (moved) => {
    const area = between(from, point(moved));
    change({ area: area.width < SMALLEST || area.height < SMALLEST ? null : area });
  };
  const end = () => {
    place.removeEventListener("pointermove", move);
    place.removeEventListener("pointerup", end);
    place.removeEventListener("pointercancel", end);
  };
  event.preventDefault();
  place.focus({ preventScroll: true });
  place.setPointerCapture(event.pointerId);
  place.addEventListener("pointermove", move);
  place.addEventListener("pointerup", end);
  place.addEventListener("pointercancel", end);
  move(event);
}

/** The arrows move the frame, and with Shift its corner. The first one draws it in the middle. */
function moveArea(event) {
  const ways = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  const way = ways[event.key];
  if (!way || !picture()?.naturalWidth) return;
  event.preventDefault();
  const { naturalWidth: wide, naturalHeight: high } = picture();
  const { area } = view;
  if (!area) return change({ area: between({ x: wide / 4, y: high / 4 }, { x: wide * 0.75, y: high * 0.75 }) });
  const [x, y] = way.map((step) => step * STEP);
  const { left, top, width, height } = area;
  if (event.shiftKey) {
    const corner = { x: Math.max(left + width + x, left + SMALLEST), y: Math.max(top + height + y, top + SMALLEST) };
    return change({ area: between({ x: left, y: top }, corner) });
  }
  const from = { x: limit(left + x, wide - width), y: limit(top + y, high - height) };
  change({ area: between(from, { x: from.x + width, y: from.y + height }) });
}

function frame({ version, isWhole }) {
  const { area } = view;
  const { naturalWidth: wide, naturalHeight: high } = picture() ?? {};
  const part = (value, whole) => `${(value / whole) * 100}%`;
  const edges = area && {
    "--left": part(area.left, wide),
    "--top": part(area.top, high),
    "--width": part(area.width, wide),
    "--height": part(area.height, high),
  };
  return h(
    "div",
    { class: `capture-frame ${isWhole ? "is-whole" : ""}`, key: `frame-${version}` },
    h(
      "div",
      { class: "capture-picture", tabindex: "0", role: "application", "aria-label": t("capture.frame"), onpointerdown: draw, onkeydown: moveArea },
      h("img", { src: `/captures/${version}`, alt: "", draggable: "false" }),
      area && h("div", { class: "capture-area", vars: edges, key: "area" }),
    ),
  );
}

export function captureCard() {
  const { capture } = state;
  if (!capture) return null;
  const { version, isWhole, isCut } = capture;
  const { area } = view;
  const take = (name) => {
    change({ area: null });
    send("take-capture", { isWhole: name === "whole" });
  };
  const chosen = area && [area.left, area.top, area.width, area.height];
  const moment = () => {
    const now = new Date();
    const two = (value) => String(value).padStart(2, "0");
    const day = [now.getFullYear(), two(now.getMonth() + 1), two(now.getDate())].join("-");
    return `${day} ${[now.getHours(), now.getMinutes(), now.getSeconds()].map(two).join(".")}`;
  };
  const size = area && t("capture.size", { width: area.width, height: area.height });
  const isOff = { disabled: !version };
  return popover(
    { label: t("action.capture"), class: "is-centred capture-card" },
    h("h2", { id: "capture-label", key: "title" }, t("action.capture")),
    choice("capture", isWhole ? "whole" : "seen", ["seen", "whole"], take),
    version ? frame(capture) : h("div", { class: "capture-frame is-waiting", key: "waiting" }, progress(t("capture.waiting"), null)),
    h("p", { class: "capture-hint", role: "status", key: "hint" }, size ?? t(isCut ? "capture.cut" : "capture.hint")),
    h(
      "div",
      { class: "form-actions", key: "actions" },
      button(t("cancel"), closePanel, { key: "cancel" }),
      button(t("capture.save"), () => send("save-capture", { area: chosen, moment: moment() }), { key: "save", ...isOff }),
      button(t("capture.copy"), () => send("copy-capture", { area: chosen }), { class: "button is-primary", key: "copy", ...isOff }),
    ),
  );
}

let wasShown = false;

/** Once everything is drawn: a picture that is no longer shown is forgotten. */
export function followCapture() {
  const isShown = view.panel?.name === "capture";
  if (wasShown && !isShown) {
    view.area = null;
    if (state.capture) send("forget-capture");
  }
  wasShown = isShown;
}

/** The program used the picture, or could not take it. */
export function forgetCapture() {
  if (view.panel?.name === "capture" && !state.capture) change({ panel: null });
}
