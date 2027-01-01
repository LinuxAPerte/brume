// Remembers what the user types in the fields that matter, until they send it. Runs apart from the
// scripts of the page, in every frame, and hears the user before them.
"use strict";
{
  const TEXT_TYPES = ["text", "email", "password", "tel", "number", ""];
  const EMAIL = /[^\s@<>"',;:]{1,64}@[^\s@<>"',;:]+/;
  const BUTTONS =
    "button, input:is([type=submit], [type=button], [type=image]), a, summary, [role=button], [role=link]";
  /** The fields where a text can matter before anything is known of it. */
  const EXPECTED = "input:is([type=email], [type=password], [type=tel], [autocomplete*=email], [autocomplete*=tel], [autocomplete*=cc-number])";
  /** Milliseconds during which a word still counts once the field holds another one. */
  const WORD_LIFE = 1000;
  /** What was typed before the last texts is too old to matter. */
  const MAX_FORMER = 60;

  /** What each field holds. */
  const current = new Map();
  /** What they held before: each letter makes another text, and any of them can leave. */
  const former = new Set();
  /** A field that showed its password is still the one of a password. */
  const passwords = new WeakSet();
  let isKnown = false;
  /** The user went into a field. */
  let isUsed = false;

  function fieldOf(event) {
    const [target] = event.composedPath();
    return target instanceof HTMLInputElement && TEXT_TYPES.includes(target.type) ? target : null;
  }

  function read(field) {
    const text = field.value;
    const use = field.autocomplete;
    if (field.type === "password") passwords.add(field);
    if (passwords.has(field)) return ["password", text];
    if (use.includes("cc-number")) return ["card", text];
    if (field.type === "tel" || use.includes("tel")) return ["phone", text];
    const email = EMAIL.exec(text);
    if (email) return ["email", email[0]];
    return (field.type === "email" || use.includes("email")) && ["email", text];
  }

  const waiting = () => [...former, ...current.values()].map(({ text, kind, at }) => ({ text, kind, at }));
  const say = (event, data) => chrome.runtime.sendMessage({ event, ...data }).catch(() => {});
  const told = () => ({ site: location.hostname, typed: waiting(), used: isUsed });
  const tell = () => say("typed", told());

  /** The browser holds the requests a moment after it hears this: too late for a text that is pasted at once. */
  function announce(field, isUse = false) {
    if (!field || (isKnown && (isUsed || !isUse))) return;
    isKnown = true;
    isUsed ||= isUse;
    tell();
  }
  for (const name of ["DOMContentLoaded", "load"])
    addEventListener(name, () => announce(document.querySelector(EXPECTED)), true);
  // The other fields, and those that come later.
  addEventListener("pointerover", (event) => announce(fieldOf(event)), true);
  addEventListener("focusin", (event) => announce(fieldOf(event), true), true);

  // The page comes back as it was, with what was typed in it.
  addEventListener("pageshow", (event) => event.persisted && isKnown && tell(), true);

  /** The field holds another text. */
  function supersede(entry) {
    former.add(entry);
    if (former.size > MAX_FORMER) former.delete(former.values().next().value);
    // An address or a number is like no other text. The start of a password can be a word that the page
    // uses elsewhere, such as "google", and so can the start of an address.
    const isWord = entry.kind === "password" || (entry.kind === "email" && !entry.text.includes("@"));
    if (isWord) setTimeout(() => former.delete(entry), WORD_LIFE);
  }

  addEventListener(
    "input",
    (event) => {
      const field = event.isTrusted && fieldOf(event);
      if (!field) return;
      isUsed = true;
      if (current.has(field)) supersede(current.get(field));
      const [kind, text] = read(field) || [];
      if (text) current.set(field, { kind, text, form: field.form, at: Date.now() });
      else current.delete(field);
      tell();
    },
    true,
  );

  /** The user sends a form, or everything when the button is in none. */
  function release(form) {
    const isSent = (entry) => !form || !entry.form || entry.form === form;
    for (const entry of former) if (isSent(entry)) former.delete(entry);
    for (const [field, entry] of current) if (isSent(entry)) current.delete(field);
    const passwords = [...(form ?? document).querySelectorAll("input[type='password']")];
    say("sent", { at: Date.now(), isSignIn: passwords.some(({ value }) => value !== "") });
    tell();
  }

  addEventListener(
    "click",
    (event) => {
      if (!event.isTrusted) return;
      const button = event.composedPath().find((node) => node instanceof Element && node.matches(BUTTONS));
      if (button) release(button.form ?? button.closest("form"));
    },
    true,
  );

  addEventListener(
    "keydown",
    (event) => {
      const field = event.isTrusted && event.key === "Enter" && !event.isComposing && fieldOf(event);
      if (field) release(field.form);
    },
    true,
  );

  chrome.runtime.onMessage.addListener((message, _, answer) => {
    if (message === "typed") answer(told());
  });
}
