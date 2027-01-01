// Texts of the interface, in the language of the settings.

import { state } from "./bridge.js";
import { EN_DATA } from "./texts/en-data.js";
import { EN } from "./texts/en.js";
import { FR_DATA } from "./texts/fr-data.js";
import { FR } from "./texts/fr.js";
import { EN_CAPTURE, FR_CAPTURE } from "./texts/capture.js";
import { EN_EXTENSIONS, FR_EXTENSIONS } from "./texts/extensions.js";
import { EN_HOME, FR_HOME } from "./texts/home.js";
import { EN_SETTINGS, FR_SETTINGS } from "./texts/simple-settings.js";
import { EN_SIMPLE, FR_SIMPLE } from "./texts/simple.js";
import { EN_LINUX, FR_LINUX } from "./texts/linux.js";

const ENGLISH = { ...EN, ...EN_DATA, ...EN_SIMPLE, ...EN_SETTINGS, ...EN_HOME, ...EN_CAPTURE, ...EN_EXTENSIONS };
const FRENCH = { ...FR, ...FR_DATA, ...FR_SIMPLE, ...FR_SETTINGS, ...FR_HOME, ...FR_CAPTURE, ...FR_EXTENSIONS };

export const isLinux = () => state.settings?.system === "linux";

export function language() {
  const chosen = state.settings?.language;
  if (chosen === "french") return "fr";
  if (chosen === "english") return "en";
  return navigator.language.startsWith("fr") ? "fr" : "en";
}

/**
 * Text for a key. `{name}` is replaced by `values.name`. A pair holds the singular and the plural,
 * chosen by `values.count`.
 */
export function t(key, values = {}) {
  const isFrench = language() === "fr";
  let text = (isFrench ? FRENCH : ENGLISH)[key];
  if (isLinux()) text = (isFrench ? FR_LINUX : EN_LINUX)[key] ?? text;
  if (Array.isArray(text)) {
    const isSingular = isFrench ? values.count < 2 : values.count === 1;
    text = text[isSingular ? 0 : 1];
  }
  // A mark never starts a line alone.
  if (isFrench) text = text.replace(/ (?=[:;?!»])|(?<=«) /g, "\u00a0");
  return text.replace(/\{(\w+)\}( ?)/g, (_, name, space) =>
    // A number stays with what it counts.
    typeof values[name] === "number" ? number(values[name]) + (space && "\u00a0") : values[name] + space,
  );
}

export function number(value) {
  return value.toLocaleString(language());
}

export function percent(value) {
  return (value / 100).toLocaleString(language(), { style: "percent" });
}

export function size(bytes) {
  const units = language() === "fr" ? ["o", "Ko", "Mo", "Go", "To"] : ["B", "KB", "MB", "GB", "TB"];
  let rank = 0;
  let value = bytes;
  while (value >= 1000 && rank < units.length - 1) {
    value /= 1024;
    rank += 1;
  }
  const digits = rank > 0 && value < 10 ? 1 : 0;
  const shown = value.toLocaleString(language(), { maximumFractionDigits: digits });
  return `${shown}\u00a0${units[rank]}`;
}

/** The day and the month stay together. */
/** In milliseconds, like the two that follow. */
export const isToday = (moment) => new Date(moment).toDateString() === new Date().toDateString();

export const time = (moment) => new Date(moment).toLocaleTimeString(language(), { timeStyle: "short" });

export function sinceThen(moment) {
  const minutes = Math.max(1, Math.round((Date.now() - moment) / 60_000));
  const [count, unit] = minutes < 60 ? [minutes, "minute"] : minutes < 1440 ? [Math.round(minutes / 60), "hour"] : [Math.round(minutes / 1440), "day"];
  return new Intl.RelativeTimeFormat(language(), { numeric: "always" }).format(-count, unit);
}

export function date(seconds) {
  const text = new Date(seconds * 1000).toLocaleString(language(), {
    dateStyle: "long",
    timeStyle: "short",
  });
  return text.replace(" ", "\u00a0");
}
