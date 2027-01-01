// The menu of an extension, by a right click on its icon.

import { send, view } from "./bridge.js";
import { known, mayOpen, options, pin } from "./extensions.js";
import { t } from "./i18n.js";
import { LINE, menu } from "./menus.js";
import { closePanel } from "./panels.js";

export function extensionMenu() {
  const { id, x, y } = view.panel;
  const one = known(id);
  if (!one) return null;
  const { isOn, isPinned } = one;
  return menu("extension", { x, y }, closePanel, [
    isOn && one.options && { label: t("extensions.options"), icon: "gear", run: () => options(one) },
    mayOpen(one) && { label: t(isPinned ? "extensions.unpin" : "extensions.pin"), icon: "pin", run: () => pin(one) },
    LINE,
    {
      label: t(isOn ? "extensions.turn-off" : "extensions.turn-on"),
      icon: isOn ? "prohibit" : "play",
      run: () => send("turn-extension", { id, isOn: !isOn }),
    },
    { label: t("extensions.remove"), icon: "trash", run: () => send("remove-extension", { id }) },
  ]);
}
