import { useEffect, useMemo, useRef, useState } from "react";

import { t } from "#i18n";

import {
  cacheLifetime,
  clearOffline,
  describeWorkspace,
  notificationText,
  offlineCopy,
  offlineIndex,
  portalKey,
  readSaved,
  rememberOffline,
  save,
  syncOffline,
} from "#model/portal";
import { PortalPage } from "#model/portalTypes";

import { refreshSocket } from "#api/portal";
import { discardShell, prepareShell } from "#api/portalShell";

const empty = {
  entries: [],
  operations: [],
  organizations: [],
  notifications: [],
};

export function usePortal(api, me, token, route) {
  const [state, setState] = useState(null);
  const [snapshots, update] = useState({});
  const [prefs, setPrefs] = useState({});
  const [error, fail] = useState("");
  const [unsaved, setUnsaved] = useState(false);
  const [offline, setOffline] = useState(false);
  const [busy, setBusy] = useState(false);
  const queue = useRef(Promise.resolve());
  const cacheCurrent = useRef(() => {});
  const bump = useRef(() => {});
  const reload = useRef(() => {});
  const cfg = me.intervals || {};
  const active = route.page === PortalPage.Workspace ? route.id : null;
  const activeId = useRef(active);
  activeId.current = active;
  const refresh = () => {
    if (latest.current) reload.current(latest.current);
    bump.current();
  };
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
    if (!prefs.offline) return;
    prepareShell().catch(() => fail(t("portal.offlineUnavailable")));
  }, [prefs.offline]);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    const known = new Map();
    let entries = [],
      pending = false,
      timer,
      again = false,
      unread;
    const read = (path) => api(path, undefined, { signal, passive: true });
    const cacheKey = (e) =>
      portalKey(me, ["offline", e.id, e.organization_user]);
    const cacheAllowed = (e) =>
      cacheLifetime(me, e) > 0 && prefsRef.current.offline;
    function stillFresh(e, record) {
      const lifetime = cacheLifetime(me, e);
      return lifetime > 0 && record?.updated > Date.now() / 1000 - lifetime;
    }
    const store = (e) => {
      const previous = known.get(e.id);
      if (
        previous &&
        previous.user === e.organization_user &&
        previous.ttl === cacheLifetime(me, e)
      )
        return previous;
      let value;
      if (cacheAllowed(e)) {
        const cached = readSaved(cacheKey(e), null);
        if (stillFresh(e, cached) && Array.isArray(cached.data?.services))
          value = { ...cached, offline: true };
        else save(cacheKey(e), null);
      }
      const record = {
        value,
        user: e.organization_user,
        ttl: cacheLifetime(me, e),
      };
      known.set(e.id, record);
      return record;
    };
    function syncIndex() {
      syncOffline(
        entries,
        prefsRef.current.offline,
        cacheKey,
        (e) => cacheLifetime(me, e),
        !me.team,
      );
    }
    function saveSnapshot(entry, { data, updated }) {
      if (cacheAllowed(entry))
        save(cacheKey(entry), {
          name: entry.name,
          updated,
          data: offlineCopy(data),
        });
    }
    cacheCurrent.current = () => {
      syncIndex();
      for (const entry of entries) {
        const snapshot = known.get(entry.id)?.value;
        if (snapshot?.data && stillFresh(entry, snapshot))
          saveSnapshot(entry, snapshot);
      }
    };
    async function load(entry) {
      const record = store(entry);
      if (record.running) return;
      record.running = true;
      try {
        const data = await read("/workspaces/" + encodeURIComponent(entry.id));
        if (!Array.isArray(data?.services)) throw Error();
        const updated = Math.floor(Date.now() / 1000);
        if (signal.aborted || known.get(entry.id) !== record) return;
        record.value = { data, updated };
        saveSnapshot(entry, record.value);
      } catch (e) {
        if (signal.aborted || known.get(entry.id) !== record) return;
        if ([401, 403, 404].includes(e.status)) {
          save(cacheKey(entry), null);
          record.value = null;
        }
        if (!stillFresh(entry, record.value)) {
          record.value = null;
          save(cacheKey(entry), null);
        }
        record.value = { ...record.value, offline: true };
      } finally {
        record.running = false;
      }
      update((old) => ({ ...old, [entry.id]: record.value }));
    }
    reload.current = (entry) => load(entry);
    async function poll() {
      if (signal.aborted) return;
      if (pending) {
        again = true;
        return;
      }
      clearTimeout(timer);
      pending = true;
      setBusy(true);
      try {
        const [items, operations, organizations, notifications] =
          await Promise.all([
            read("/workspaces"),
            read("/operations").catch(() => []),
            me.team ? [] : read("/organizations").catch(() => []),
            read("/notifications").catch(() => []),
          ]);
        if (signal.aborted) return;
        entries = items;
        const visible = new Set(items.map((e) => e.id));
        for (const id of known.keys())
          if (!visible.has(id)) {
            known.delete(id);
          }
        setOffline(false);
        syncIndex();
        const alerts = notifications.filter((n) => !n.read);
        if (
          unread &&
          prefsRef.current.browser &&
          window.Notification?.permission === "granted"
        ) {
          for (const item of alerts
            .filter(
              (n) =>
                !unread.has(n.id) &&
                !prefsRef.current.muted?.includes(n.workspace),
            )
            .slice(0, 3)) {
            try {
              const { title, message } = notificationText(item, items);
              new Notification(title || t("portal.workstationPortal"), {
                body: message || title || t("portal.newActivity"),
                tag: item.workspace || item.id,
              });
            } catch {
              /* Some devices require a service worker. */
            }
          }
        }
        unread = new Set(alerts.map((n) => n.id));
        setState({ entries, operations, organizations, notifications });
        update(Object.fromEntries(items.map((e) => [e.id, store(e).value])));
        fail("");
        const work = entries.filter((e) => e.id !== activeId.current);
        async function worker() {
          while (work.length && !signal.aborted) await load(work.shift());
        }
        await Promise.all(Array.from({ length: 6 }, worker));
      } catch (e) {
        if (signal.aborted) return;
        setOffline(!!e.unavailable);
        fail(e.message);
        update((old) =>
          Object.fromEntries(
            entries.map((e) => [
              e.id,
              {
                ...(stillFresh(e, old[e.id]) ? old[e.id] : null),
                offline: true,
              },
            ]),
          ),
        );
      } finally {
        pending = false;
        if (!signal.aborted) {
          setBusy(false);
          timer = setTimeout(poll, again ? 500 : (cfg.background || 15) * 1000);
          again = false;
        }
      }
    }
    bump.current = poll;
    function disconnected() {
      setOffline(true);
      poll();
    }
    window.addEventListener("offline", disconnected);
    window.addEventListener("online", poll);
    const disconnect = refreshSocket(token, poll, cfg.reconnect);
    let touched = Date.now();
    function interact(event) {
      if (event.isTrusted && me.team && Date.now() - touched > 30000) {
        touched = Date.now();
        api("/me", undefined, { signal }).catch(() => {});
      }
    }
    document.addEventListener("pointerdown", interact);
    document.addEventListener("keydown", interact);
    read("/preferences")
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
      .catch(() => {})
      .finally(poll);
    return () => {
      controller.abort();
      clearTimeout(timer);
      disconnect();
      window.removeEventListener("offline", disconnected);
      window.removeEventListener("online", poll);
      document.removeEventListener("pointerdown", interact);
      document.removeEventListener("keydown", interact);
    };
  }, [me, api, token]);
  const { entries, operations, organizations, notifications } = state || empty;
  const list = useMemo(
    () => entries.map((e) => describeWorkspace(e, snapshots[e.id], operations)),
    [entries, snapshots, operations],
  );
  const current = list.find((e) => e.id === active);
  const latest = useRef(current);
  latest.current = current;
  useEffect(() => {
    if (!current) return;
    const read = () => latest.current && reload.current(latest.current);
    read();
    const timer = setInterval(read, (cfg.active || 2) * 1000);
    return () => clearInterval(timer);
  }, [current?.id, cfg.active]);
  return {
    api,
    me,
    route,
    ready: !!state,
    offline: offline && prefs.offline,
    entries: list,
    current,
    operations,
    organizations,
    notifications,
    refresh,
    prefs,
    preferences,
    busy,
    unsaved,
    error,
  };
}
