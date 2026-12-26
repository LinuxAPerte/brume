// The banner of the demonstration, which the installer opens to show a style. `src/app/demo.rs` has the pages.

import { language } from "./i18n.js";

const TEXTS = {
  fr: "Démonstration : des pages d’exemple, sans Internet. Fermez la fenêtre pour revenir.",
  en: "Demonstration: example pages, without the Internet. Close the window to go back.",
};

if (location.search === "?demo") {
  const banner = document.createElement("p");
  banner.className = "demo-banner";
  banner.setAttribute("role", "status");
  document.body.append(banner);
  // The language comes with the first state, and can change.
  const translate = () => (banner.textContent = TEXTS[language()] ?? TEXTS.en);
  new MutationObserver(translate).observe(document.documentElement, { attributeFilter: ["lang"] });
}
