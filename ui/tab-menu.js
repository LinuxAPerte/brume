// The menu of a tab, with the groups where it can go.

import { send, state, view } from "./bridge.js";
import { t } from "./i18n.js";
import { LINE, menu } from "./menus.js";
import { copy } from "./parts.js";
import { closePanel, openPanel } from "./panels.js";
import { groupName } from "./column.js";

function places({ id, group }, x, y) {
  const others = state.tabs.groups.filter((known) => known.id !== group);
  return [
    ...others.map((known) => ({
      label: groupName(known),
      colour: known.colour,
      run: () => send("group", { action: "move", tab: id, group: known.id }),
    })),
    LINE,
    group !== null && {
      label: t("group.leave"),
      icon: "x",
      run: () => send("group", { action: "move", tab: id, group: null }),
    },
    { label: t("group.new"), icon: "plus", keys: group === null && `Alt ${t("key.shift")} G`, run: () => openPanel("group-edit", { tab: id, x, y }) },
  ];
}

/** `pin` is the bookmark of a pinned site, whose tab can be closed. */
export function tabMenu() {
  const { x, y, tab: id, pin } = view.panel;
  const tab = state.tabs.list.find((known) => known.id === id);
  if (!tab && !pin) return null;
  const isPage = tab?.kind === "page";
  const isGrouped = tab && tab.group !== null;
  const siblings = isGrouped ? state.tabs.list.filter((known) => known.group === tab.group) : state.tabs.list;
  return menu("tab", { x, y }, closePanel, [
    pin
      ? { label: t("pin.remove"), icon: "pin", run: () => send("group", { action: "unpin", id: pin }) }
      : isPage && !tab.veiled && { label: t("pin.add"), icon: "pin", run: () => send("group", { action: "pin", tab: id }) },
    tab && !pin && { label: t("group.move"), icon: "group", items: places(tab, x, y) },
    isPage && { label: t("tab.duplicate-short"), icon: "copy", run: () => send("duplicate-tab", { id }) },
    isPage && !tab.veiled && { label: t("tab.copy-address"), icon: "link", run: () => copy(tab.url) },
    LINE,
    isPage && {
      label: t("tab.sleep"),
      icon: "moon",
      isDisabled: tab.sleep === "closed",
      run: () => send("group", { action: "sleep", tab: id }),
    },
    isPage && {
      label: t(tab.muted ? "tab.unmute" : "tab.mute"),
      icon: tab.muted ? "speaker-high" : "speaker-slash",
      run: () => send("mute-tab", { id, muted: !tab.muted }),
    },
    LINE,
    tab && { label: t("tab.close-short"), icon: "x", keys: "Ctrl W", run: () => send("close-tab", { id }) },
    tab && {
      label: t(isGrouped ? "group.close-others" : "tab.close-others-short"),
      icon: "close-others",
      isDisabled: siblings.length < 2,
      run: () =>
        isGrouped ? send("group", { action: "close", id: tab.group, except: id }) : send("close-other-tabs", { id }),
    },
    {
      label: t("tab.reopen-short"),
      icon: "reopen",
      keys: `Ctrl ${t("key.shift")} T`,
      isDisabled: !state.tabs.canReopen,
      run: () => send("run", { action: "reopen-tab" }),
    },
  ]);
}
