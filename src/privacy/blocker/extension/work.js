// Remembers what the user did in a page: its scripts can hold it without showing anything. Runs apart from
// them, in every frame.
"use strict";
{
  /**
   * Fields that the user changed. A field can leave the page or be emptied by it, while its scripts still have
   * the content: only the user can make it forgotten, by erasing a field that the page never changed.
   */
  const edited = new Map();
  /** Keys that gave no text to a field: the page reads them itself. */
  let isKeyWaiting = false;
  let hasLostKeys = false;
  /** Something was dropped or pasted. The page can take it itself, and then no field changes. */
  let hasGiven = false;
  /** The page took a text that was pasted outside of a field: nobody can tell whether it still has it. */
  let hasTaken = false;
  let hasSentFiles = false;
  let hasUsedKeys = false;
  /** One press or one key is enough: what it changed can be in the scripts only. */
  let hasActed = false;
  /** A link is pressed: nothing is known until the page has had the click. */
  let isLinkWaiting = false;
  /** A link was followed. If the page is still there, it kept the click for itself. */
  let hasFollowed = false;
  let isWheelWatched = false;
  /** Keys that the page has received, without what it did with them yet. */
  let watchedKeys = 0;
  const told = new Set();

  const CONTENTS = "img, picture, video, audio, canvas, svg, table, hr, object";
  const FIELDS =
    "label, select, textarea, input:not([type=button], [type=submit], [type=reset], [type=image])";
  /** These keys say nothing to a page. */
  const QUIET_KEYS = /^(Control|Shift|Alt|AltGraph|Meta|\w+Lock|F\d+|Audio\w+|Media\w+|PrintScreen)$/;
  const MOVING_KEYS = [" ", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"];
  /** Milliseconds left to a page to move after a key or the wheel. */
  const MOVE_DELAY = 200;

  const SECRETS = "[type='password'], [autocomplete~='one-time-code'], [maxlength='1']";
  const NUMBERS =
    "[type='tel'], [type='number'], [inputmode='numeric'], [inputmode='decimal'], [pattern*='0-9'], [pattern*='\\\\d']";
  const LONGEST_CODE = 8;
  const CODE_NAMES = /otp|2fa|mfa|passcode|one.?time|verif|(^|[^a-z])(code|pin)([^a-z]|$)/i;

  /** The password or the code that it waits for is often being looked for in another tab. */
  function isSecret(field) {
    if (!["password", "text", "tel", "number"].includes(field.type)) return false;
    if (!field.checkVisibility({ visibilityProperty: true })) return false;
    const isShort = field.maxLength > 0 && field.maxLength <= LONGEST_CODE;
    return (
      field.matches(SECRETS) ||
      (isShort && field.matches(NUMBERS)) ||
      CODE_NAMES.test(`${field.name} ${field.id} ${field.autocomplete}`)
    );
  }

  globalThis.asksSecret = (root) => [...root.querySelectorAll("input")].some(isSecret);

  /** The browser remembers it for the next pages of the site, or for a page that removes this frame. */
  function tell(isWritten) {
    if (told.has(isWritten)) return;
    told.add(isWritten);
    // Fails when the filters are being replaced.
    chrome.runtime.sendMessage({ event: "worked", isWritten }).catch(() => {});
  }

  function act() {
    hasActed = true;
    if (window !== top) tell(false);
    // A password can be filled by the browser, then sent with a button.
    if (globalThis.asksSecret(document)) tell(true);
  }

  function isFilled(field) {
    if (["checkbox", "radio", "file"].includes(field.type)) return true;
    if (typeof field.value === "string") return field.value.trim() !== "";
    // The real field is in a part that the page closed: only the element around it is known.
    if (!field.isContentEditable) return true;
    return field.textContent.trim() !== "" || field.querySelector(CONTENTS) !== null;
  }

  const contentOf = (field) => field.value ?? field.textContent;
  const editedField = (field) => [...edited].find(([known]) => known.deref() === field)?.[1];

  /** A press can be on a paragraph of a text: the field is around it. */
  function fieldAt(event) {
    let field = event.composedPath()[0];
    if (typeof field.value === "string") return field;
    while (field.parentElement?.isContentEditable) field = field.parentElement;
    return field.isContentEditable ? field : null;
  }

  /**
   * The page may have changed the field since the last key. It can also write what comes now by itself, as many editors do:
   * no change of the field is then announced.
   */
  function compare(event) {
    const field = event.isTrusted && fieldAt(event);
    if (!field) return;
    let past = editedField(field);
    if (!past) {
      past = { wasFilled: false, isManaged: false, isSearch: isSearch(field), content: contentOf(field) };
      edited.set(new WeakRef(field), past);
    }
    past.isManaged ||= contentOf(field) !== past.content;
    if (!past.isSearch) tell(true);
  }

  /** The words of a search only matter to the page that has them. */
  const isSearch = (field) =>
    Boolean(field.closest?.("[type='search'], [role='search'], search, [name='q'], [name='search_query']"));

  function remember(event) {
    if (!event.isTrusted) return;
    isKeyWaiting = false;
    const field = event.composedPath()[0];
    let past = editedField(field);
    if (!past) {
      past = { wasFilled: false, isManaged: false, isSearch: isSearch(field) };
      edited.set(new WeakRef(field), past);
    }
    const isErased = event.inputType?.startsWith("delete") && !past.isManaged;
    past.wasFilled = isFilled(field) || (past.wasFilled && !isErased);
    past.isSent = false;
    past.content = contentOf(field);
    if (!past.isSearch) tell(true);
  }

  const linkOf = (event) =>
    event.composedPath().find((node) => node instanceof HTMLAnchorElement && node.href);
  const isOnField = (event) => Boolean(event.composedPath()[0].closest?.(FIELDS));

  function noteKey(event) {
    if (!event.isTrusted) return;
    hasUsedKeys = true;
    const { key } = event;
    // Both together are the key AltGr. The space moves the page.
    const isCommand = event.ctrlKey !== event.altKey || event.metaKey;
    if (key.length === 1 && key !== " " && !isCommand) {
      hasLostKeys ||= isKeyWaiting;
      isKeyWaiting = true;
      if (hasLostKeys) tell(true);
      return;
    }
    // The page can leave at once.
    if (key === "Enter") return act();
    const isEditing = event.composedPath()[0].isContentEditable || isOnField(event);
    const isForPage = !isCommand && !isEditing && !QUIET_KEYS.test(key);
    const place = scrollY;
    watchedKeys += 1;
    // The page has its turn first.
    setTimeout(() => {
      watchedKeys -= 1;
      const isMove = MOVING_KEYS.includes(key) && scrollY !== place;
      if (event.defaultPrevented || (isForPage && !isMove)) act();
    }, MOVE_DELAY);
  }

  /** A page can take the wheel for itself, to zoom in a map or to turn its pages. */
  function noteWheel(event) {
    if (!event.isTrusted || isWheelWatched) return;
    isWheelWatched = true;
    const place = scrollY;
    setTimeout(() => {
      isWheelWatched = false;
      if (event.defaultPrevented && scrollY === place) act();
    }, MOVE_DELAY);
  }

  function isOnScrollBar({ clientX, clientY }) {
    const page = document.scrollingElement;
    return page !== null && (clientX >= page.clientWidth || clientY >= page.clientHeight);
  }

  function notePress(event) {
    if (!event.isTrusted || isOnField(event) || isOnScrollBar(event)) return;
    if (linkOf(event)) isLinkWaiting = true;
    else act();
  }

  function noteClick(event) {
    if (!event.isTrusted || isOnField(event)) return;
    const link = linkOf(event);
    if (!link) return act();
    const isElsewhere =
      event.type !== "click" || event.ctrlKey || event.shiftKey || !["", "_self"].includes(link.target);
    setTimeout(() => {
      isLinkWaiting = false;
      if (event.defaultPrevented && event !== globalThis.linkPress) act();
      else hasFollowed ||= !isElsewhere;
    });
  }

  function noteGiven(event) {
    if (!event.isTrusted) return;
    hasGiven = true;
    hasSentFiles ||= (event.dataTransfer ?? event.clipboardData).types.includes("Files");
    if (!isSearch(event.composedPath()[0])) tell(true);
    compare(event);
    // The page has its turn first.
    if (event.type === "paste" && !fieldAt(event)) setTimeout(() => (hasTaken ||= event.defaultPrevented));
  }

  // The answers to a question of the page, such as the name and the password, were sent with it.
  function noteSent({ target }) {
    if (!target.querySelector?.("[type='password']")) return;
    for (const field of edited.values()) field.isSent = true;
    tell(true);
  }

  /** Height of the page before the user goes down. What comes after it could be something else next time. */
  let ownHeight = 0;
  const pageHeight = () => document.scrollingElement?.scrollHeight ?? 0;
  const measure = () => (ownHeight = Math.max(ownHeight, pageHeight()));
  const isBeyond = () => scrollY > 0 && scrollY + innerHeight > ownHeight + 1;

  /** The engine shows it in a frame of its own, where nothing can be read. */
  const isForeign = () =>
    document.contentType === "application/pdf" || document.querySelector("embed") !== null;

  /** A page that was stopped now would never say what it did with the last gesture. */
  globalThis.isUndecided = () => watchedKeys > 0 || isWheelWatched;

  /** What the user typed or gave, and is still there. Read by the browser before it stops the page. */
  globalThis.hasTyped = () =>
    hasSentFiles ||
    hasTaken ||
    [...edited].some(([known, { wasFilled, isSent, isSearch }]) => {
      if (isSent || isSearch) return false;
      const field = known.deref();
      return field?.isConnected ? isFilled(field) : wasFilled;
    });

  /** What the scripts of the page may still hold, and the places that it could not go back to. */
  globalThis.hasWorked = (hasCanvas) =>
    hasGiven ||
    isKeyWaiting ||
    hasLostKeys ||
    hasActed ||
    isLinkWaiting ||
    hasFollowed ||
    [...edited.values()].some(({ wasFilled }) => wasFilled) ||
    (hasCanvas && hasUsedKeys) ||
    isBeyond() ||
    isForeign();

  /** A film without sound is a decoration, unless the user started it with a press. */
  globalThis.isHalfPlayed = (film) =>
    film.paused && film.currentTime > 0 && !film.ended && !film.muted && film.volume > 0;

  addEventListener("beforeinput", compare, true);
  addEventListener("input", remember, true);
  addEventListener("change", remember, true);
  addEventListener("submit", noteSent, true);
  // The finger that moves a page begins like a press: only its end tells them apart.
  addEventListener("pointerdown", (event) => event.pointerType !== "touch" && notePress(event), true);
  addEventListener("pointerup", (event) => event.pointerType === "touch" && notePress(event), true);
  for (const name of ["click", "auxclick", "contextmenu"]) addEventListener(name, noteClick, true);
  addEventListener("drop", noteGiven, true);
  addEventListener("paste", noteGiven, true);
  addEventListener("keydown", noteKey, true);
  addEventListener("wheel", noteWheel, { capture: true, passive: true });
  addEventListener("load", measure);
  addEventListener("scroll", measure, { once: true });
  // The engine can keep the page and show it again when the user goes back.
  addEventListener("pagehide", () => (hasFollowed = isLinkWaiting = false));
}
