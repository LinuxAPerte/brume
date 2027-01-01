// Starts the interface and puts the screens together.

import { mayMove, wake } from "./art.js";
import { focusAddress, hasSuggestions, setGuess, setHistory } from "./address.js";
import { addingCard } from "./adding.js";
import { bookmarkPanel } from "./bookmark.js";
import { refresh, send, showsPage, start, state, view } from "./bridge.js";
import { h, render } from "./dom.js";
import { downloadsPanel } from "./downloads.js";
import { afterTabs, beforeTabs } from "./drag.js";
import { watchDrops } from "./drop.js";
import { extensionMenu } from "./extension-menu.js";
import { captureCard, followCapture, forgetCapture } from "./capture.js";
import { extensionsPanel, extensionWindow, followExtension, forgetExtension } from "./extensions.js";
import { favouritesBar, folderMenu, measureBar, openFolderPanel, restMenu } from "./favourites.js";
import { closeFind, findBar, openFind } from "./find.js";
import { fullscreenNotice, reportNotice } from "./fullscreen.js";
import { answer } from "./gestures.js";
import { watchGivingButtons } from "./giving.js";
import { language } from "./i18n.js";
import { applyLook, fitCells, zoom } from "./look.js";
import { bookmarkMenu, mainMenu, pageMenu, rememberField } from "./menus.js";
import { mullvadPanel, setProbe } from "./mullvad.js";
import { newTabPage } from "./newtab.js";
import { bubbleBar } from "./bubble.js";
import { blockedWindow, sealedNotice, showToast, toast, watchToast } from "./notices.js";
import { palette } from "./palette.js";
import { lastPicture, pagePicture } from "./picture.js";
import { closePanel, openPanel } from "./panels.js";
import { loadingPage, problemPage } from "./problem.js";
import { readingPage } from "./reading.js";
import { prompt } from "./prompts.js";
import { fadeGone, remember } from "./leave.js";
import { goToWantedSection, openSection, settingsPage, travel } from "./settings.js";
import { bookmarksPanel } from "./bookmarks.js";
import { besideOf, column } from "./column.js";
import { groupEdit, groupList } from "./groups.js";
import { tabLook } from "./look-at.js";
import { overview } from "./overview.js";
import { tabMenu } from "./tab-menu.js";
import { visitsMenu } from "./visits.js";
import { sitePanel } from "./site.js";
import { followActiveTab } from "./tabs.js";
import { tabStrip, toolbar } from "./toolbar.js";
import { offerCard } from "./offers.js";
import { updateCard } from "./updates.js";
import { loginsHere, loginsPanel, showPassword } from "./vault.js";
import { welcome } from "./welcome.js";
import { expectKeyboard, holdLostField, isWriting, keepEarly, leaveField, mayTakeKeyboard } from "./writing.js";
import { placeEarly, usedField, watchWriting } from "./writing.js";

const app = document.getElementById("app");

const PANELS = {
  site: sitePanel,
  bookmark: bookmarkPanel,
  logins: loginsPanel,
  downloads: downloadsPanel,
  mullvad: mullvadPanel,
  menu: mainMenu,
  palette,
  "tab-menu": tabMenu,
  visits: visitsMenu,
  "group-list": groupList,
  "tab-look": tabLook,
  "group-edit": groupEdit,
  overview,
  bookmarks: bookmarksPanel,
  "bookmark-menu": bookmarkMenu,
  "bar-folder": folderMenu,
  "bar-rest": restMenu,
  "open-folder": openFolderPanel,
  capture: captureCard,
  "add-extension": addingCard,
  extension: extensionWindow,
  extensions: extensionsPanel,
  "extension-menu": extensionMenu,
};

/** Panels that describe the page and make no sense without it. */
const PAGE_PANELS = ["site", "bookmark", "logins"];

function content() {
  const { page } = state;
  if (!page || showsPage()) return null;
  if (page.kind === "new-tab") return newTabPage();
  if (page.kind === "settings") return settingsPage();
  if (page.reading) return state.reading && readingPage();
  if (page.problem) return page.picture && page.problem.kind === "load" ? lastPicture() : problemPage();
  if (page.picture) return pagePicture();
  return state.question?.kind !== "sign-in" && loadingPage();
}

/** What the user opened or is typing stays above the questions of the pages. */
function panel() {
  if (state.question?.kind === "leaving") return prompt();
  if (state.menu?.inPage) return pageMenu();
  const opened = view.panel ? PANELS[view.panel.name]() : state.question && !hasSuggestions() && prompt();
  // The menu of a field goes above what holds the field.
  return state.menu ? [opened, pageMenu()] : opened;
}

function draw() {
  const field = usedField();
  forgetOldState();
  // A panel takes its place from what is on screen: a question can be there before anything is.
  const isEmpty = !document.getElementById("content");
  const isVertical = state.settings.tabLayout === "vertical";
  applyLook();
  fitCells();
  const isBare = state.window.fullscreen;
  beforeTabs();
  remember(document.querySelectorAll(".menu, .popover, .toast"));
  // Written again, even the same one makes the engine look at the style of every element.
  if (document.documentElement.lang !== language()) document.documentElement.lang = language();
  render(app, [
    h(
      "div",
      {
        class: [
          "frame",
          isVertical ? "is-vertical" : "is-horizontal",
          isBare && "is-bare",
          !state.window.focused && "is-inactive",
          !mayMove() && "is-still",
          view.typed && "is-typing",
        ]
          .filter(Boolean)
          .join(" "),
      },
      isVertical ? [toolbar(true), column()] : tabStrip(),
      h(
        "div",
        { class: "column", key: "column" },
        !isVertical && toolbar(false),
        favouritesBar(),
        view.find && findBar(),
        bubbleBar(),
        blockedWindow(),
        sealedNotice(),
        toast(),
        offerCard() ?? updateCard(),
        h("main", { id: "content", class: showsPage() ? "is-page" : "", key: "content" }, content()),
      ),
      !state.window.maximized && h("div", { class: "top-edge", "data-drag": "resize-top", key: "edge" }),
    ),
    h("div", { class: "layer", key: "layer" }, !isEmpty && panel(), fullscreenNotice()),
  ]);
  holdLostField(field);
  keepKeyboard();
  placeEarly();
  goToWantedSection();
  measureBar();
  followActiveTab();
  afterTabs();
  fadeGone();
  answer();
  welcome();
  watchToast();
  reportNotice();
  report();
  followExtension();
  followCapture();
  watchGivingButtons();
  if (isEmpty) refresh();
}

/**
 * The control in use can go away with what it was for, such as a list that was cleared, and a question
 * waits for the end of what was being typed.
 */
function keepKeyboard() {
  if (document.activeElement === document.body) {
    document.querySelector(".layer [tabindex='-1']")?.focus();
  }
}

let lastTab = null;

/** Closes what belonged to another tab or to a page that is gone. */
function forgetOldState() {
  if (state.tabs.active !== lastTab) {
    lastTab = state.tabs.active;
    wake();
    if (view.panel?.name !== "palette") view.panel = null;
    if (view.find) closeFind(true);
    view.typed = null;
  }
  if (view.find && !showsPage()) closeFind(true);
  if (state.page?.kind !== "page" && PAGE_PANELS.includes(view.panel?.name) && !view.panel.bookmark) {
    view.panel = null;
  }
  forgetExtension();
  forgetCapture();
  // Its button is only there with an account of this site.
  if (view.panel?.name === "logins" && !loginsHere().length) view.panel = null;
}

const reported = { overlay: false, field: null, isUsing: false, onScreen: false, insets: "", isUsed: false, turn: 0 };

/** Tells the browser where the page goes, and whether something is above it. */
function report() {
  const content = document.getElementById("content");
  const box = content.getBoundingClientRect();
  const { clientWidth: width, clientHeight: height } = document.documentElement;
  // Its border stays visible around the page. `clientTop` is rounded, unlike what is drawn at 150 %.
  const { borderLeftWidth, borderTopWidth } = getComputedStyle(content);
  const insets = {
    left: zoom() * (box.left + parseFloat(borderLeftWidth)),
    top: zoom() * (box.top + parseFloat(borderTopWidth)),
    right: zoom() * Math.max(0, width - box.right),
    bottom: zoom() * Math.max(0, height - box.bottom),
  };
  const { fullscreen } = state.window;
  const key = [fullscreen, ...Object.values(insets)].join();
  if (key !== reported.insets) {
    reported.insets = key;
    send("layout", { insets, fullscreen });
  }
  const overlay = Boolean(view.panel || state.menu || state.question || hasSuggestions());
  const used = document.hasFocus() ? document.activeElement : null;
  const field = usedField();
  const isUsing = isWriting();
  const isLookedAt = Boolean(overlay && view.panel?.isLookedAt && !state.menu && !state.question && !hasSuggestions());
  if (overlay !== reported.overlay || isUsing !== reported.isUsing || isLookedAt !== reported.isLookedAt) {
    // The screen that held the field gave its place to a page, which may already be there.
    const isLost = !isUsing && used === document.body && reported.onScreen && !reported.field?.isConnected;
    // Once closed, the keyboard goes to the page unless something is being typed here.
    send("overlay", { open: overlay, focused: Boolean(isUsing || (overlay && used && !isLookedAt)), isLookedAt, turn: reported.turn });
    if (isLost && !overlay) send("focus-page");
  }
  Object.assign(reported, { overlay, field, isUsing, isLookedAt, onScreen: Boolean(field?.closest("#content")) });
  // Brume can have its own bars: this page then only stays for the rest.
  const others = ".layer > :not([data-gone]), .column > :not(.toolbar, #content, [data-gone])";
  const isUsed = Boolean(overlay || isUsing || document.querySelector(others));
  if (isUsed !== reported.isUsed) send("used", { used: isUsed });
  reported.isUsed = isUsed;
}

const OPENERS = {
  address: focusAddress,
  find: openFind,
  "new-group": () => {
    const { active } = state.tabs;
    openPanel("group-edit", { tab: active, ...besideOf(document.querySelector(`.frame [data-tab="${active}"]`) ?? app) });
  },
  // Shown by its own state.
  question: () => {},
  // Unlike the command of the user, it never closes the panel.
  "file-check": () => mayTakeKeyboard() && openPanel("downloads"),
};

/** The buttons on the side of the mouse, which the engine only gives to the pages of the web. */
document.addEventListener("mouseup", (event) => {
  const action = { 3: "back", 4: "forward" }[event.button];
  if (!action) return;
  event.preventDefault();
  send("run", { action });
});

start(draw, {
  open: ({ panel: name, data, turn }) => {
    // What was said before is older than this request.
    reported.turn = turn;
    expectKeyboard();
    if (OPENERS[name]) {
      closePanel();
      OPENERS[name]();
    } else if (name === "section") openSection(data.section);
    else if (name === "travel") travel(data);
    else if (view.panel?.name === name) closePanel();
    else if (!PAGE_PANELS.includes(name) || state.page?.kind === "page") {
      openPanel(name, data ?? {});
    }
    placeEarly();
  },
  leave: leaveField,
  early: ({ text }) => keepEarly(text),
  toast: showToast,
  guess: setGuess,
  history: setHistory,
  password: showPassword,
  probe: setProbe,
});

window.addEventListener("resize", refresh);
watchWriting(
  () => state.window.focused,
  (isLeaving) => {
    report();
    // A question can wait behind: the user goes to it first.
    if (isLeaving && (!reported.overlay || reported.isLookedAt)) send("focus-page");
  },
);
document.addEventListener("focusin", report);
document.addEventListener("focusout", () =>
  // The next element has the keyboard after this event.
  setTimeout(() => {
    keepKeyboard();
    report();
  }),
);

document.addEventListener("pointerdown", (event) => {
  const area = event.target.dataset?.drag;
  if (area === undefined) return;
  if (event.button === 0) send("drag", { area: area || "move" });
});

document.addEventListener("contextmenu", (event) => {
  // The fields use the menu of the browser, which can paste.
  if (event.target.matches("input:is([type='text'], [type='number'], [type='password'])")) {
    return rememberField(event.target);
  }
  event.preventDefault();
  if (event.target.dataset?.drag === "") send("window", { action: "menu" });
});

watchDrops();
send("ready");
new PerformanceObserver((list, observer) => {
  if (!list.getEntriesByName("first-contentful-paint").length) return;
  observer.disconnect();
  send("drawn");
}).observe({ type: "paint", buffered: true });
