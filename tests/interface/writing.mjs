// Who has the keyboard when a field goes away, without a browser.

import { equal } from "node:assert/strict";
import { pathToFileURL } from "node:url";

const listeners = {};
const listen = (kind, then) => (listeners[kind] = then);
globalThis.window = globalThis;
globalThis.chrome = { webview: { postMessage() {}, addEventListener() {} } };
globalThis.addEventListener = () => {};
globalThis.document = { activeElement: null, hasFocus: () => true, addEventListener: listen };

const folder = pathToFileURL(`${process.argv[2]}/`);
const { view } = await import(new URL("bridge.js", folder));
const { expectKeyboard, holdLostField, isWriting, keepEarly, leaveField, mayTakeKeyboard, placeEarly, watchWriting } = await import(
  new URL("writing.js", folder),
);
watchWriting(() => true, () => {});

const body = { matches: () => false, closest: () => null };
const key = (name) => listeners.keydown({ key: name, target: document.activeElement, preventDefault() {}, stopPropagation() {} });

/** The user is in a field, does something, and the field goes away. Says whether a question may then take the keyboard. */
function lost(act) {
  const field = { id: "search-field", isConnected: true, matches: () => true, closest: () => field };
  document.activeElement = field;
  listeners.focusin({ target: field });
  act();
  field.isConnected = false;
  document.activeElement = body;
  holdLostField(field);
  const isFree = mayTakeKeyboard();
  equal(isWriting(), !isFree);
  leaveField();
  return isFree;
}

equal(lost(() => {}), false, "nobody asked for it");
equal(lost(() => key("a")), false, "in the middle of a word");
equal(lost(() => key("Enter")), true, "Enter");
equal(lost(() => listeners.pointerdown({ target: body })), true, "a click elsewhere");
equal(lost(leaveField), true, "a shortcut of the browser");
equal(lost(() => (leaveField(), key("a"))), false, "a word after a shortcut");
equal(lost(() => key("Escape")), true, "Escape in an empty field");
view.typed = { text: "exam" };
equal(lost(() => key("Escape")), false, "Escape that only gives the address back");
view.typed = null;

/** A field of the page, with the selection of its text. */
function fieldWith(id, value) {
  return {
    id,
    value,
    selectionStart: 0,
    selectionEnd: value.length,
    heard: [],
    matches: (names) => names.split(", ").some((name) => name === "input" || name === `#${id}`),
    setSelectionRange(start, end) {
      Object.assign(this, { selectionStart: start, selectionEnd: end });
    },
    setRangeText(text, start, end, mode) {
      this.value = this.value.slice(0, start) + text + this.value.slice(end);
      const move = (place) => (mode === "end" ? start + text.length : place > end ? place + text.length - (end - start) : place);
      this.setSelectionRange(move(this.selectionStart), move(this.selectionEnd));
    },
    /** A letter that the engine gives to the field. */
    type(letter) {
      const { value, selectionStart, selectionEnd } = this;
      this.value = value.slice(0, selectionStart) + letter + value.slice(selectionEnd);
      this.setSelectionRange(selectionStart + 1, selectionStart + 1);
    },
    dispatchEvent(event) {
      this.heard.push([event.type, this.value]);
    },
  };
}

/** What is typed for a field that the user asks for: "early" comes from the browser, "typed" from the engine. */
function arrived(field, ...steps) {
  document.activeElement = field;
  expectKeyboard();
  for (const [way, letters] of steps) {
    if (way === "early") keepEarly(letters);
    else [...letters].forEach((letter) => field.type(letter));
  }
  return field.value;
}

const ADDRESS = "https://lamp.test/";
equal(arrived(fieldWith("address-field", ADDRESS), ["early", "secret"]), "secret", "they replace the address");
equal(arrived(fieldWith("address-field", ADDRESS), ["early", "se"], ["typed", "cret"]), "secret", "the first ones");
equal(arrived(fieldWith("address-field", ADDRESS), ["typed", "cret"], ["early", "se"]), "secret", "the first ones, heard last");
equal(arrived(fieldWith("address-field", ADDRESS), ["early", "s"], ["early", "e"], ["typed", "cret"]), "secret", "one by one");
equal(arrived(fieldWith("address-field", ADDRESS), ["early", "s"], ["typed", "ret"], ["early", "ec"]), "secret", "around the others");
equal(arrived(fieldWith("search-field", ""), ["early", "s"], ["typed", "ecret"]), "secret", "a new tab");
const told = fieldWith("address-field", ADDRESS);
arrived(told, ["early", "s"], ["early", "e"]);
equal(JSON.stringify(told.heard), '[["input","s"],["input","se"]]', "the field says that it has changed");
equal(told.selectionStart, 2, "what follows goes behind");

/** Keys that the interface hears while none of its fields has the keyboard, before the request for one. */
function overtook(field, keys, ...steps) {
  document.activeElement = body;
  keys.forEach(key);
  document.activeElement = field;
  expectKeyboard();
  placeEarly();
  for (const [way, letters] of steps) {
    if (way === "early") keepEarly(letters);
    else [...letters].forEach((letter) => field.type(letter));
  }
  return field.value;
}

equal(overtook(fieldWith("address-field", ADDRESS), ["s"], ["typed", "ecret"]), "secret", "a letter that overtakes the request");
equal(overtook(fieldWith("address-field", ADDRESS), ["c"], ["typed", "ret"], ["early", "se"]), "secret", "between the others");
equal(overtook(fieldWith("address-field", ADDRESS), ["c"], ["early", "s"], ["early", "e"]), "sec", "after the first ones");
equal(overtook(fieldWith("address-field", ADDRESS), ["x", "Control", "s"], ["typed", "ecret"]), "secret", "after the shortcut only");
equal(overtook(fieldWith("address-field", ADDRESS), ["x", "Enter"]), ADDRESS, "for something else");
equal(overtook(fieldWith("user", ""), ["s"]), "", "for another field");
equal(overtook(fieldWith("address-field", ADDRESS), ["Escape"]), ADDRESS, "kept only once");
document.activeElement = body;
key("x");
listeners.pointerdown({ target: body });
equal(overtook(fieldWith("address-field", ADDRESS), []), ADDRESS, "a click came since");
// The field of a password went away: its end does not go to the address.
lost(() => key("a"));
const secret = { id: "secret", isConnected: false, matches: () => true };
holdLostField(secret);
listeners.focusin({ target: secret });
holdLostField(secret);
equal(isWriting(), true);
equal(overtook(fieldWith("address-field", ADDRESS), ["x", "y"]), ADDRESS, "the end of a password");
leaveField();

// The password of a question was not what the user asked for.
equal(arrived(fieldWith("user", ""), ["early", "secret"]), "", "another field");
// The palette is drawn after its letters.
document.activeElement = body;
expectKeyboard();
keepEarly("se");
const late = fieldWith("find-field", "");
document.activeElement = late;
placeEarly();
equal(late.value, "se", "a field that comes late");
placeEarly();
equal(late.value, "se", "only once");
document.activeElement = body;
expectKeyboard();
keepEarly("se");
const { now } = performance;
performance.now = () => now.call(performance) + 2500;
document.activeElement = fieldWith("address-field", ADDRESS);
placeEarly();
equal(document.activeElement.value, ADDRESS, "the user went elsewhere since");
performance.now = now;
