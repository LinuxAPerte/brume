// Runs in its own world, where the scripts of the page cannot change anything. Returns what was done.
(origin, username, password) => {
  if (window.top !== window || location.origin !== origin) return "other-site";
  // In a form, the name of a field hides the property that has the same name.
  const { closest, getAttribute, matches } = Element.prototype;
  const parentOf = Object.getOwnPropertyDescriptor(Node.prototype, "parentElement").get;
  const isFaded = (field) => {
    let opacity = 1;
    for (let element = field; element; element = parentOf.call(element)) {
      const style = getComputedStyle(element);
      opacity *= style.opacity;
      const isAltered = style.maskImage !== "none" || style.mixBlendMode !== "normal";
      if (opacity < 0.5 || isAltered || style.filter.includes("opacity")) return true;
    }
    return false;
  };
  // Some sites write the name of the field over it, in a label or in an element without background.
  const showsField = (element, field) => {
    if (closest.call(element, "label")?.control === field) return true;
    const { backgroundColor, backgroundImage } = getComputedStyle(element);
    const isReplaced = matches.call(element, "img, video, canvas, iframe, object, embed, svg, svg *");
    return backgroundColor === "rgba(0, 0, 0, 0)" && backgroundImage === "none" && !isReplaced;
  };
  // Its whole height is seen in at least one place.
  const isInView = (field) => {
    const { left, top, width, height } = field.getBoundingClientRect();
    return [0.1, 0.5, 0.9].some((x) =>
      [0.2, 0.5, 0.8].every((y) => {
        const found = document.elementsFromPoint(left + width * x, top + height * y);
        const depth = found.indexOf(field);
        return depth >= 0 && found.slice(0, depth).every((element) => showsField(element, field));
      }),
    );
  };
  // The user sees it: it is not cut, covered, out of the page or nearly transparent.
  const isSeen = (field) => {
    if (isFaded(field)) return false;
    if (isInView(field)) return true;
    // In the middle, where the bars that stay on the screen do not cover it.
    field.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    return isInView(field);
  };
  const isUsable = (field) => {
    const { width, height } = field.getBoundingClientRect();
    const isVisible = field.checkVisibility({ opacityProperty: true, visibilityProperty: true });
    return isVisible && width > 40 && height > 12 && !field.disabled && !field.readOnly && isSeen(field);
  };
  const kinds = (field) => field.autocomplete.toLowerCase().split(/\s+/);
  const fields = [...document.querySelectorAll("input")].filter(isUsable);
  const secret = fields.find(
    (field) => field.type === "password" && !kinds(field).includes("new-password"),
  );
  const isName = (field) =>
    ["text", "email", "tel"].includes(field.type) && !kinds(field).includes("one-time-code");
  const looksLikeName = (field) =>
    isName(field) &&
    (kinds(field).some((kind) => ["username", "email", "webauthn"].includes(kind)) ||
      field.type === "email" ||
      /user|login|e-?mail|identifi/i.test(`${field.name} ${field.id}`));
  let name;
  if (secret) {
    const near = fields.filter((field) => field.form === secret.form && isName(field));
    const before = near.filter(
      (field) => field.compareDocumentPosition(secret) & Node.DOCUMENT_POSITION_FOLLOWING,
    );
    name = near.find((field) => kinds(field).includes("username")) ?? before.at(-1);
  } else name = fields.find(looksLikeName);
  if (!secret && !name) return "no-form";

  // The text would leave without encryption.
  const { form } = secret ?? name;
  const buttons = [...document.querySelectorAll("[formaction]")].filter((button) => form && button.form === form);
  const targets = [
    form && getAttribute.call(form, "action"),
    ...buttons.map((button) => button.getAttribute("formaction")),
  ];
  if (targets.some((target) => new URL(target ?? "", document.baseURI).protocol !== "https:")) return "unsafe";

  const write = (field, text) => {
    field.focus();
    field.value = text;
    for (const type of ["input", "change"]) field.dispatchEvent(new Event(type, { bubbles: true }));
  };
  if (name && username) write(name, username);
  // The page may have hidden it when it received the name.
  if (!secret || !isUsable(secret)) return "name-only";
  write(secret, password);
  return "filled";
}
