// What the user is writing in the interface. A page can take its field away, or ask something, at any time: it never gets the
// end of the word, which can be a password.

import { view } from "./bridge.js";

/** What the user was writing in went away without them: the interface keeps the keyboard until they move on. */
let isHeld = false;
/** The last gesture was the end of what was written: the field then goes away for the user. */
let hasFinished = false;

/** The browser gives the keyboard to the interface, which only hears it a little later. */
let isExpected = false;

const NOTHING = { text: "", time: 0 };
/** What the user typed while the keyboard was on its way to the field that they asked for. */
let early = NOTHING;
/** What was already put in this field. */
let placed = "";
/** What the user typed here while no field had the keyboard: a letter can overtake the request for a field. */
let loose = NOTHING;
let isAsked = false;
const WANTED_FIELDS = "#address-field, #search-field, #find-field, .palette-field input";
/** Milliseconds: later, the field that is in use is not the one that was asked for. */
const TOO_LATE = 2000;

export function expectKeyboard() {
  isExpected = !document.hasFocus();
  early = NOTHING;
  placed = "";
  isAsked = true;
}

const recent = ({ text, time }) => (performance.now() - time > TOO_LATE ? "" : text);
const longer = (typed, text) => ({ text: recent(typed) + text, time: performance.now() });

const writes = ({ key, ctrlKey, altKey, metaKey }) => key.length === 1 && !(ctrlKey || altKey || metaKey);

/** What comes before a shortcut is not for the field that it opens. What follows a lost field can be a password. */
function forgetLoose(event) {
  if (isHeld || !(writes(event) || event.key === "Shift")) loose = NOTHING;
}

/** The field can come between a key and its letter: only the letter says who receives it. */
function keepLoose(event) {
  if (!isHeld && writes(event) && !usedField()) loose = longer(loose, event.key);
}

/** The field where the user writes, if the interface really has the keyboard. */
export function usedField() {
  const used = (isExpected || document.hasFocus()) && document.activeElement;
  return used && used.matches("input") ? used : null;
}

export function isWriting() {
  return Boolean(isHeld || usedField());
}

/** Something that the user did not ask for does not take the keyboard from what they are writing. */
export function mayTakeKeyboard() {
  return hasFinished || !isWriting();
}

/** The user goes elsewhere with a shortcut, which only the browser hears. */
export function leaveField() {
  hasFinished = true;
  isHeld = false;
}

/** `field` was in use before the last drawing. */
export function holdLostField(field) {
  if (field && !field.isConnected && !hasFinished) isHeld = true;
}

/** `onrelease` is called when the user moves on, with whether they want to leave the interface. */
export function watchWriting(isInFront, onrelease) {
  const release = (isLeaving) => {
    if (!isHeld) return;
    isHeld = false;
    onrelease(isLeaving);
  };
  // A field only gets the keyboard from the user, unlike the panel of a question.
  document.addEventListener("focusin", ({ target }) => {
    if (!target.matches("input")) return;
    isHeld = false;
    hasFinished = false;
  });
  document.addEventListener(
    "keydown",
    (event) => {
      const { key, target } = event;
      forgetLoose(event);
      if (isHeld && !event.ctrlKey && ["Escape", "Tab", "Enter", " "].includes(key)) {
        // A name, Tab, a password and Enter are typed in one go: nothing here moves or answers meanwhile.
        event.preventDefault();
        event.stopPropagation();
        if (key === "Escape") release(true);
        return;
      }
      // Escape first gives the address back, and the field keeps the keyboard. Enter goes to the next result of a search.
      hasFinished = (key === "Escape" && !view.typed) || (key === "Enter" && !event.isComposing && target.id !== "find-field");
    },
    true,
  );
  document.addEventListener("keypress", keepLoose, true);
  document.addEventListener(
    "pointerdown",
    ({ target }) => {
      loose = NOTHING;
      // A click in the field that already has the keyboard says nothing.
      hasFinished = !target.closest("input, label");
      release(false);
    },
    true,
  );
  window.addEventListener("focus", () => {
    isExpected = false;
  });
  window.addEventListener("blur", () => (loose = NOTHING));
  // The page has received the keyboard. Another window does not count: the user comes back.
  window.addEventListener("blur", () => setTimeout(() => isInFront() && !document.hasFocus() && release(false), 100));
}

export function keepEarly(text) {
  early = longer(early, text);
  placeEarly();
}

/** The field can appear after its letters. They go before those that it received itself, and take the place of the address. */
export function placeEarly() {
  const field = isAsked || early.text ? usedField() : null;
  if (!field?.matches(WANTED_FIELDS)) return;
  const first = recent(early);
  const text = first + (isAsked ? recent(loose) : "");
  early = loose = NOTHING;
  isAsked = false;
  if (!text) return;
  const { value, selectionStart, selectionEnd } = field;
  const isUntouched = selectionStart === 0 && selectionEnd === value.length;
  const at = !isUntouched && value.startsWith(placed) ? placed.length : 0;
  field.setRangeText(text, at, isUntouched ? value.length : at, isUntouched ? "end" : "preserve");
  if (field.selectionStart === at) field.setSelectionRange(at + text.length, at + text.length);
  placed = value.slice(0, isUntouched ? 0 : at) + first;
  field.dispatchEvent(new Event("input", { bubbles: true }));
}
