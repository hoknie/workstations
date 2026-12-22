import es from "./es.mjs";
import { formatMessage } from "./messages.mjs";
import ru from "./ru.mjs";
import zh from "./zh.mjs";

export const languages = {
  en: "English",
  es: "Espa\u00f1ol",
  zh: "\u7b80\u4f53\u4e2d\u6587",
  ru: "\u0420\u0443\u0441\u0441\u043a\u0438\u0439",
};
const catalogs = { en: {}, es, zh, ru };
const storageKey = "ws.language";

export function languageFor(value) {
  return Object.hasOwn(languages, value) ? value : "en";
}

function preference() {
  if (typeof window === "undefined") return;
  for (const storage of ["localStorage", "sessionStorage"]) {
    try {
      const value = window[storage]?.getItem(storageKey);
      if (value != null) return value;
    } catch {
      // Browser privacy settings can block access to either store.
    }
  }
}

export let locale = languageFor(preference());
const listeners = new Set();

export function subscribeLanguage(listener) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function switchLanguage(value) {
  const next = languageFor(value);
  if (next === locale) return;
  locale = next;
  for (const storage of ["localStorage", "sessionStorage"]) {
    try {
      window[storage].setItem(storageKey, next);
      break;
    } catch {
      // The current tab still works when persistence is unavailable.
    }
  }
  for (const listener of listeners) listener();
}

export function translate(language, key, values) {
  const catalog = catalogs[languageFor(language)];
  const text = Object.hasOwn(catalog, key) ? catalog[key] : key;
  if (!values) return text;
  return text.replace(/\{(\w+)\}/g, (match, name) => values[name] ?? match);
}

export const t = (key, values) => translate(locale, key, values);

export function serverMessage(message) {
  if (!message) return "";
  // Strings are local UI keys, including connection and history notices.
  return typeof message === "string"
    ? t(message)
    : formatMessage(message, t, locale);
}
