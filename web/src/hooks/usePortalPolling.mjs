import { useEffect, useRef, useState } from "react";

import { portalSnapshots } from "#hooks/portalSnapshots";

import { JobStatus } from "#model/operations";

import { refreshSocket } from "#api/portal";
import { portalFeeds } from "#api/portalFeeds";

export function usePortalPolling({
  me,
  api,
  token,
  active,
  showProgress,
  prefsRef,
  initialize,
  bump,
  cacheCurrent,
}) {
  const [state, setState] = useState(null);
  const [snapshots, update] = useState({});
  const [error, fail] = useState("");
  const [offline, setOffline] = useState(false);
  const [busy, setBusy] = useState(false);
  const reload = useRef(() => {});
  const cfg = me.intervals || {};
  const tracking = state?.operations.some(
    (job) =>
      (showProgress || (active && job.workspace === active)) &&
      job.actor === me.id &&
      [JobStatus.Pending, JobStatus.Running].includes(job.status),
  );
  useEffect(() => {
    if (!tracking) return;
    const controller = new AbortController();
    const { signal } = controller;
    let timer;
    async function progress() {
      try {
        const operations = await api("/operations", undefined, {
          signal,
          passive: true,
        });
        if (signal.aborted || !Array.isArray(operations)) return;
        setState((old) => ({
          ...old,
          operations,
          errors: { ...old.errors, operations: undefined },
        }));
      } catch (error) {
        if (!signal.aborted)
          setState((old) => ({
            ...old,
            errors: { ...old.errors, operations: error },
          }));
      } finally {
        if (!signal.aborted) timer = setTimeout(progress, 1000);
      }
    }
    progress();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [tracking, api]);
  const activeId = useRef(active);
  activeId.current = active;
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    const feeds = portalFeeds();
    let pending = false,
      timer,
      again = false;
    const read = (path, onSnapshot) =>
      api(path, undefined, { signal, passive: true, onSnapshot });
    const snapshots = portalSnapshots({ me, prefsRef, read, signal, update });
    cacheCurrent.current = snapshots.persist;
    reload.current = snapshots.load;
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
        const result = await feeds(read, me.team, signal, prefsRef);
        if (signal.aborted) return;
        setOffline(false);
        setState(result);
        snapshots.reconcile(result.entries);
        fail("");
        const work = result.entries.filter((e) => e.id !== activeId.current);
        async function worker() {
          while (work.length && !signal.aborted)
            await snapshots.load(work.shift());
        }
        await Promise.all(Array.from({ length: 6 }, worker));
      } catch (e) {
        if (signal.aborted) return;
        setOffline(!!e.unavailable);
        fail(e.message);
        snapshots.disconnected();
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
    initialize(read, signal).finally(poll);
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

  return { state, snapshots, error, offline, busy, reload };
}
