// Downloads of this session.

import { emblem } from "./art.js";
import { change, send, state, view } from "./bridge.js";
import { h } from "./dom.js";
import { fileCheck } from "./filecheck.js";
import { isLinux, size, t } from "./i18n.js";
import { button, icon, iconButton, progress } from "./parts.js";
import { popover } from "./panels.js";

const act = (item, action) => () => send("download", { id: item.id, action });

/** Part of the running downloads that is done, or `null` when it is not known. */
export function overallProgress() {
  const running = state.downloads.filter((item) => item.state === "running");
  if (!running.length || running.some((item) => !item.total)) return null;
  const sum = (key) => running.reduce((total, item) => total + item[key], 0);
  return sum("received") / sum("total");
}

const failures = () => state.downloads.filter((item) => ["failed", "disk-error"].includes(item.state));

/** A file was lost since the list was last open. */
export function hasNewFailure() {
  return view.panel?.name !== "downloads" && failures().some(({ id }) => !view.knownFailures?.includes(id));
}

/** Leaving now would lose the file. */
const isUnfinished = (item) => ["running", "paused", "dangerous", "held"].includes(item.state);

function detail(item) {
  const amount = item.total
    ? t("download.amount", { received: size(item.received), total: size(item.total) })
    : size(item.received);
  switch (item.state) {
    case "running":
      return `${amount} · ${item.host ?? ""}`;
    case "paused":
      return `${t("download.paused")} · ${amount}`;
    case "done":
      return item.isEndKnown
        ? `${size(item.received)} · ${item.host ?? ""}`
        : t("download.unsure", { received: size(item.received) });
    case "dangerous":
      if (item.isMoving) return t("download.keeping");
      // It may be gone, and not set aside.
      return t(item.inspection?.state === "failed" ? "download.unreadable" : "download.dangerous");
    default:
      return t(`download.${item.state}`);
  }
}

function controls(item) {
  switch (item.state) {
    case "running":
      return [
        // The engine of Linux cannot stop a download for a while.
        !isLinux() && iconButton("pause", t("download.pause"), act(item, "pause")),
        iconButton("x", t("download.cancel"), act(item, "cancel")),
      ];
    case "paused":
      return [
        iconButton("play", t("download.resume"), act(item, "resume")),
        iconButton("x", t("download.cancel"), act(item, "cancel")),
      ];
    case "dangerous":
      return [];
    case "held":
      return [
        item.canRetry && iconButton("arrow-clockwise", t("download.retry"), act(item, "retry")),
        iconButton("x", t("download.cancel"), act(item, "cancel")),
      ];
    case "done":
      return [
        item.canHarm &&
          iconButton(
            "file-magnifying-glass",
            t("file.details"),
            () => change({ file: view.file === item.id ? null : item.id, sandbox: null, sharing: null }),
            { "aria-expanded": String(view.file === item.id) },
          ),
        iconButton("folder", t("download.reveal"), act(item, "reveal")),
        iconButton("x", t("download.forget"), act(item, "forget")),
      ];
    default:
      return [
        item.canResume
          ? iconButton("play", t("download.resume"), act(item, "resume"))
          : item.canRetry && iconButton("arrow-clockwise", t("download.retry"), act(item, "retry")),
        iconButton("x", t("download.forget"), act(item, "forget")),
      ];
  }
}

function row(item) {
  const isDone = item.state === "done";
  // A tick next to a program would look like an approval.
  const isPlain = isDone && !item.canHarm;
  const isUnsure = isDone && !item.isEndKnown;
  const isActive = item.state === "running" || item.state === "paused";
  const needsCare = ["dangerous", "held", "failed", "disk-error"].includes(item.state);
  const text = [
    h("span", { class: "download-name" }, item.name),
    h("span", { class: "download-detail" }, detail(item)),
  ];
  return h(
    "li",
    { class: `download ${needsCare ? "needs-care" : ""} ${isUnsure ? "is-unsure" : ""} ${item.state === "paused" ? "is-paused" : ""}`, key: item.id },
    icon(needsCare || isUnsure ? "warning" : isPlain ? "check" : item.state === "deleted" ? "trash" : "file"),
    isDone
      ? h(
          "button",
          {
            type: "button",
            class: "download-text",
            title: t(item.canHarm ? "download.reveal" : "download.open"),
            onclick: act(item, item.canHarm ? "reveal" : "open"),
          },
          text,
        )
      : h("div", { class: "download-text" }, text),
    h("div", { class: "download-controls" }, controls(item)),
    (item.state === "dangerous" || (isDone && item.canHarm && view.file === item.id)) && fileCheck(item),
    isActive &&
      progress(item.name, item.total ? item.received / item.total : null),
  );
}

export function downloadsPanel() {
  const items = state.downloads;
  view.knownFailures = failures().map(({ id }) => id);
  const hasFinished = !items.every(isUnfinished);
  return popover(
    { anchor: "downloads-button", label: t("download.title"), class: "downloads-panel" },
    h(
      "header",
      {},
      h("h2", {}, t("download.title")),
      hasFinished &&
        button(t("download.forget-all"), () => send("forget-downloads"), { class: "button is-small" }),
    ),
    items.length
      ? h("ul", { class: "download-list" }, items.map(row))
      : h("div", { class: "empty-panel" }, emblem("plateau"), h("p", {}, t("download.empty"))),
  );
}
