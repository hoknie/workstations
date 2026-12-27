import { useEffect, useRef, useState } from "react";

import { t } from "#i18n";

import { clearOffline, offlineIndex, rememberOffline } from "#model/portal";

import { discardShell, prepareShell } from "#api/portalShell";

export function usePortalPreferences(api, bump, cacheCurrent) {
  const [prefs, setPrefs] = useState({});
  const [unsaved, setUnsaved] = useState(false);
  const [shellError, fail] = useState("");
  const queue = useRef(Promise.resolve());
  const prefsRef = useRef(prefs);
  function preferences(patch) {
    const next = { ...prefsRef.current, ...patch };
    if (patch.offline === false) {
      clearOffline();
      discardShell();
    }
    prefsRef.current = next;
    setPrefs(next);
    if (patch.offline) {
      cacheCurrent.current();
      bump.current();
    }
    queue.current = queue.current
      .then(() => api("/preferences", next, { method: "PUT" }))
      .then(() => setUnsaved(false))
      .catch((e) => {
        setUnsaved(true);
        if (e.unavailable) bump.current();
      });
  }
  useEffect(() => {
    fail("");
    if (!prefs.offline) return;
    prepareShell().catch(() => fail(t("portal.offlineUnavailable")));
  }, [prefs.offline]);

  function initialize(read, signal) {
    return read("/preferences")
      .then((p) => {
        if (
          !signal.aborted &&
          p &&
          typeof p === "object" &&
          !Object.keys(prefsRef.current).length
        ) {
          if (!p.offline && offlineIndex()) {
            rememberOffline(null);
            discardShell();
          }
          prefsRef.current = p;
          setPrefs(p);
        }
      })
      .catch(() => {});
  }
  return { prefs, prefsRef, preferences, unsaved, initialize, shellError };
}
