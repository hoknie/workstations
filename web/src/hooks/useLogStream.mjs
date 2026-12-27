import { useEffect, useRef } from "react";

import { OutputPhase } from "#model/appearance";
import { liveLogs, prependLogs } from "#model/logs";
import { Op } from "#model/operations";

export function pendingLogs(names, target) {
  return {
    id: crypto.randomUUID(),
    title: { key: "common.logs", target },
    names,
    action: Op.Logs,
    phase: OutputPhase.Pending,
    output: "",
  };
}

export function useLogStream({
  open,
  result,
  setResult,
  socket,
  online,
  profile,
}) {
  const watcher = useRef(null);
  function showLogs(id, data, error) {
    setResult((old) =>
      old?.id === id
        ? {
            ...old,
            phase: error ? OutputPhase.Error : OutputPhase.Done,
            ...(error
              ? { output: error, pages: 0, hasMore: false }
              : liveLogs(old, data)),
          }
        : old,
    );
  }
  async function loadEarlier() {
    if (!result?.hasMore || result.loading) return;
    const { id, names, output } = result;
    const offset = output.split("\n").length - 1;
    const update = (change) =>
      setResult((old) => (old?.id === id ? { ...old, ...change(old) } : old));
    update(() => ({ loading: true, pageError: null }));
    try {
      const page = await socket.current.request({
        action: Op.Logs,
        names,
        profile: profile.current,
        log_offset: offset,
      });
      update((old) => {
        const merged = prependLogs(old, page);
        return merged
          ? { ...merged, loading: false }
          : { loading: false, pageError: "common.logsChangedTryAgain" };
      });
    } catch (e) {
      update(() => ({
        loading: false,
        pageError: e.reconnecting ? null : (e.cause ?? e.message),
      }));
    }
  }
  const logName = open && result?.action === Op.Logs ? result.names[0] : null;
  const logID = logName && result.id;
  useEffect(() => {
    if (!online || !logName) return;
    let active = true;
    watcher.current = logID;
    const client = socket.current;
    client
      .request(
        { action: Op.Logs, names: [logName], profile: profile.current },
        logID,
      )
      .then((data) => {
        if (active) showLogs(logID, data);
      })
      .catch((e) => {
        // A new watch will resume this panel. Keep any loaded history.
        if (active && !e.reconnecting)
          showLogs(logID, null, e.cause ?? e.message);
      });
    return () => {
      active = false;
      watcher.current = null;
      client.request({ action: Op.Unwatch, names: [] }).catch(() => {});
    };
  }, [logID, online, logName]);
  return { watcher, showLogs, loadEarlier };
}
