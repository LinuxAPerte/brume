// Tells the browser that the user sends a password: it can then offer to stay signed in. The password itself is
// never told. Does what `seal.js` does on Windows, in the page itself only.
"use strict";
if (window === top) {
  const BUTTONS =
    "button, input:is([type=submit], [type=button], [type=image]), a, summary, [role=button], [role=link]";

  // Not a `function`: this file follows others in one script, where its name would replace the same one of theirs.
  const release = (form) => {
    const passwords = [...(form ?? document).querySelectorAll("input[type='password']")];
    if (passwords.some(({ value }) => value !== "")) chrome.runtime.sendMessage({ event: "sent", at: Date.now() });
  };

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
      const [field] = event.composedPath();
      const isSent = event.isTrusted && event.key === "Enter" && !event.isComposing;
      if (isSent && field instanceof HTMLInputElement) release(field.form);
    },
    true,
  );
}
