// The card of what Brume proposes by itself: the tabs that a sudden stop took away, a site that would forget the user, or an
// engine that was corrected.

import { send, showsPage, state } from "./bridge.js";
import { h } from "./dom.js";
import { givingButton } from "./giving.js";
import { t } from "./i18n.js";
import { button, icon } from "./parts.js";

const ICONS = { reopen: "reopen", stay: "key", engine: "shield-check", default: "browser" };

export function offerCard() {
  const { offer } = state;
  if (!offer) return null;
  const { kind, isBusy } = offer;
  const answer = (accepts) => () => send("answer-offer", { offer: kind, accepts });
  const accept = [t(`offer.${kind}-accept`), JSON.stringify(offer), answer(true), { class: "button is-small is-primary" }];
  return h(
    "section",
    { class: `update-card is-offer ${showsPage() ? "is-docked" : ""}`, role: "status", key: `offer-${kind}` },
    icon(ICONS[kind]),
    h(
      "div",
      { class: "update-text" },
      h("strong", {}, t(`offer.${kind}`, offer)),
      h("p", {}, t(isBusy ? "offer.engine-busy" : `offer.${kind}-detail`)),
    ),
    h(
      "div",
      { class: "update-actions" },
      button(t(`offer.${kind}-refuse`), answer(false), { class: "button is-small" }),
      !isBusy && givingButton(...accept),
    ),
  );
}
