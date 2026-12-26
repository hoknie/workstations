import { Language } from "#model/appearance";
import { Readiness, ResourceFilter } from "#model/resources";

import en from "./en.mjs";
import es from "./es.mjs";
import { formatMessage } from "./messages.mjs";
import ru from "./ru.mjs";
import zh from "./zh.mjs";

export const languages = {
  [Language.English]: "English",
  [Language.Spanish]: "Español",
  [Language.Chinese]: "简体中文",
  [Language.Russian]: "Русский",
};
const catalogs = { en, es, zh, ru };
const storageKey = "ws.language";

export function languageFor(value) {
  return Object.hasOwn(languages, value) ? value : Language.English;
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

function updateLanguage(next) {
  if (next === locale) return;
  locale = next;
  for (const listener of listeners) listener();
}

function onStorage(event) {
  // Read the latest shared value even if several writes are queued.
  if (event.key === storageKey || event.key === null)
    updateLanguage(languageFor(preference()));
}

export function subscribeLanguage(listener) {
  listeners.add(listener);
  if (listeners.size === 1)
    globalThis.window?.addEventListener?.("storage", onStorage);
  return () => {
    listeners.delete(listener);
    if (!listeners.size)
      globalThis.window?.removeEventListener?.("storage", onStorage);
  };
}

export function switchLanguage(value) {
  const next = languageFor(value);
  if (next === locale) return;
  for (const storage of ["localStorage", "sessionStorage"]) {
    try {
      window[storage].setItem(storageKey, next);
      break;
    } catch {
      // The current tab still works when persistence is unavailable.
    }
  }
  updateLanguage(next);
}

// Stable API values, log levels and saved filter names are independent of UI copy.
export const wireKeys = {
  [ResourceFilter.All]: "common.all",
  [ResourceFilter.Running]: "state.running",
  [ResourceFilter.Stopped]: "state.stopped",
  [ResourceFilter.Problems]: "common.problems",
  development: "common.development",
  production: "common.production",
  [Readiness.Available]: "common.available",
  [Readiness.Started]: "common.started",
  [Readiness.Completed]: "common.completed",
  TRACE: "logs.level.trace",
  DEBUG: "logs.level.debug",
  INFO: "logs.level.info",
  NOTICE: "logs.level.notice",
  WARN: "logs.level.warn",
  WARNING: "logs.level.warning",
  ERROR: "logs.level.error",
  FATAL: "logs.level.fatal",
  PANIC: "logs.level.panic",
  "Access denied": "diagnostic.operationDenied",
  "Workspace busy": "portal.workspaceBusy",
  "Not found": "common.notFound",
  "Revision conflict": "common.revisionConflict",
  "Workspace unavailable": "portal.workspaceUnavailable",
  "Sign in again to continue.": "portal.signInAgainToContinue",
  "Sign in required": "portal.signInRequired",
  "Request refused": "resources.requestRefused",
  "Operation not permitted": "common.operationNotPermitted",
  "Error details were not saved.": "common.errorDetailsWereNotSaved",
};

export function translate(language, key, values) {
  const catalog = catalogs[languageFor(language)];
  const id = Object.hasOwn(wireKeys, key) ? wireKeys[key] : key;
  const text = Object.hasOwn(catalog, id)
    ? catalog[id]
    : Object.hasOwn(en, id)
      ? en[id]
      : key;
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
