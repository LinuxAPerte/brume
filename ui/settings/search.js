// The search among all the choices, with the words that people use: see `ui/texts/settings-words.js`.

import { state } from "../bridge.js";
import { isLinux, language, t } from "../i18n.js";
import { isSimple } from "../look.js";
import { WORDS } from "../texts/settings-words.js";

const isWindows = () => !isLinux();
const isInCells = () => !isSimple();

/** The page of each choice, the text that names it there, and when it is there. */
const CHOICES = [
  ["home", "settings.default-browser", () => state.settings.defaultBrowser !== null],
  ["home", "settings.search"],
  ["home", "settings.language"],
  ["look", "settings.theme"],
  ["look", "settings.style"],
  ["look", "settings.accent"],
  ["look", "settings.glass", isSimple],
  ["look", "settings.cells", isInCells],
  ["look", "settings.letters", isInCells],
  ["look", "settings.site-icons", isInCells],
  ["look", "settings.backdrop"],
  ["look", "settings.bar-buttons"],
  ["tabs", "settings.place"],
  ["tabs", "settings.tab-height"],
  ["tabs", "settings.hover-preview"],
  ["tabs", "settings.offer-open-tab"],
  ["tabs", "settings.reopen-tabs", isWindows],
  ["tabs", "settings.offer-reopen", isWindows],
  ["tabs", "settings.close-forgotten"],
  ["tabs", "settings.offer-groups"],
  ["tabs", "settings.keep-groups", isWindows],
  ["tabs", "settings.bookmarks-bar"],
  ["tabs", "settings.coming"],
  ["tabs", "settings.bookmarks-file"],
  ["privacy", "guard.block"],
  ["privacy", "guard.hold", isWindows],
  ["privacy", "guard.isolate"],
  ["privacy", "guard.forget"],
  ["privacy", "settings.banners"],
  ["privacy", "settings.refusal", isWindows],
  ["privacy", "settings.https"],
  ["privacy", "settings.links"],
  ["sites", "site.permissions"],
  ["sites", "sites.kept", isWindows],
  ["sites", "sites.unblocked"],
  ["sites", "sites.http"],
  ["sites", "sites.turbo", isWindows],
  ["sites", "sites.veiled", isWindows],
  ["passwords", "settings.passwords"],
  ["downloads", "settings.folder"],
  ["downloads", "settings.ask"],
  ["downloads", "settings.analysis"],
  ["extensions", "settings.extensions"],
  ["advanced", "settings.memory-saver"],
  ["advanced", "sites.awake"],
  ["advanced", "settings.fast-bars"],
  ["advanced", "mullvad.title"],
  ["advanced", "mullvad.proxy"],
  ["advanced", "filters.title"],
  ["about", "update.title", () => Boolean(state.update)],
  ["about", "home.news"],
  ["about", "settings.to-know"],
];

export const choices = () => CHOICES.filter(([, , isThere]) => isThere?.() ?? true).map(([page, name]) => ({ page, name }));

const split = (text) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

/** "cookies" also finds "cookie". */
const words = (text) => split(text).map((word) => (word.length > 3 ? word.replace(/[sx]$/, "") : word));

/** 2 for the word itself, 1 for its start. */
const likeness = (known, word) => Math.max(0, ...known.map((one) => (one === word ? 2 : Number(one.startsWith(word)))));

/** The choices that have the most of the words of `text`: first those that have the words themselves, and in their name. */
export function found(text) {
  const typed = words(text);
  const long = typed.filter((word) => word.length > 2);
  const asked = long.length ? long : typed;
  const sum = (values) => values.reduce((total, value) => total + value, 0);
  const all = choices().map(({ page, name }) => {
    const title = words(t(name));
    const known = [...title, ...words(`${WORDS[language()][name] ?? ""} ${t(`settings.${page}`)}`)];
    const found = asked.map((word) => likeness(known, word));
    return {
      page,
      name,
      count: found.filter(Boolean).length,
      rank: sum(found) * 100 + sum(asked.map((word) => likeness(title, word))),
    };
  });
  const best = Math.max(...all.map((one) => one.count));
  return best ? all.filter((one) => one.count === best).sort((one, other) => other.rank - one.rank) : [];
}
