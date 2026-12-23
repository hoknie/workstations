import { useEffect, useMemo, useRef, useState } from "react";

import { t } from "#i18n";

import { cleanOutput, liveLogs, prependLogs } from "#model/logs";
import { append, formatTitle, operation } from "#model/operation";
import { labels } from "#model/status";

import { connect } from "#api/socket";

export const ACTIVITY = Symbol("activity");
export const JOB = Symbol("job");
export const OUTPUT = Symbol("output");

function useNamedJob(job, data) {
  // A resumed operation can arrive before the first workspace snapshot.
  const taskName =
    job?.action === "action" && job.task && data?.profile === job.profile
      ? data.services
          .find((s) => s.name === job.names[0])
          ?.actions?.find((task) => task.id === job.task)?.name
      : null;
  return useMemo(
    () =>
      taskName && !job.title.name
        ? { ...job, title: { ...job.title, name: taskName } }
        : job,
    [job, taskName],
  );
}

function completedJob(snapshot) {
  const { result } = snapshot;
  return {
    ...operation(snapshot),
    complete: true,
    error: result.error,
    cancelled: result.cancelled,
    summary: result.data?.summary,
    output: cleanOutput(result.data?.output),
  };
}

export function useWorkspace(token, { restore, setChecked }) {
  const [adminChange, setAdminChange] = useState({});
  const [bindingRevision, setBindingRevision] = useState(0);
  const [data, setData] = useState(null),
    [error, setError] = useState(""),
    [pending, setPending] = useState("");
  const [panel, setPanel] = useState(null),
    [result, setResult] = useState(null);
  const profile = useRef();
  const socket = useRef(null),
    watcher = useRef(null),
    busy = useRef(false);
  const [job, setJob] = useState(null);
  const [online, setOnline] = useState(false);
  const activeJob = job && !job.complete;
  const [recovered, setRecovered] = useState(null);
  const selectionRequest = useRef(null);
  useEffect(() => {
    if (!job?.complete || !selectionRequest.current) return;
    if (selectionRequest.current !== job.requestId) return;
    selectionRequest.current = null;
    if (!job.error && !job.cancelled) setChecked([]);
  }, [job, setChecked]);
  // Keep only the drawer identity in this tab. Progress and logs come from the server.
  useEffect(() => {
    if (!job) return;
    if (panel === JOB && !job.complete)
      sessionStorage.setItem("ws.openJob", job.id);
    else sessionStorage.removeItem("ws.openJob");
  }, [panel, job?.id, job?.complete]);
  function snapshot(next) {
    restore(next);
    if (profile.current !== next.profile) {
      setResult(null);
      setPanel((current) => (current === JOB ? current : null));
    }
    document.title = next.workspace
      ? next.workspace + " - Workstation"
      : "Workstation";
    profile.current = next.profile;
    setData({ ...next, time: new Date() });
    setError("");
  }
  async function refresh(manual = false, next = profile.current) {
    if (manual) setPending("Refreshing");
    try {
      snapshot(
        await socket.current.request({
          action: "status",
          names: [],
          profile: next,
        }),
      );
    } catch (e) {
      setError(e.cause ?? e.message);
    } finally {
      if (manual) setPending("");
    }
  }
  useEffect(() => {
    let batch = [],
      frame;
    function flush() {
      cancelAnimationFrame(frame);
      if (!batch.length) return;
      const events = batch;
      batch = [];
      setJob((old) =>
        old && events[0].id === old.id ? append(old, events) : old,
      );
    }
    const client = connect(token, (event) => {
      switch (event.type) {
        case "ready": {
          flush();
          setOnline(true);
          setAdminChange({});
          setError("");
          const resumed = event.active ?? event.completed;
          const openJob = sessionStorage.getItem("ws.openJob");
          if (
            openJob &&
            (openJob === resumed?.id || openJob === resumed?.requestId)
          )
            setPanel(JOB);
          if (event.active) {
            // A new job can already be running when the previous result arrives.
            if (event.completed) setRecovered(completedJob(event.completed));
            setJob((old) => {
              const resumed = operation(event.active);
              if (old?.id !== resumed.id) return resumed;
              return {
                ...resumed,
                requestId: old.requestId,
                resources: new Map([...old.resources, ...resumed.resources]),
                title: old.title,
              };
            });
          } else if (event.completed) {
            const done = completedJob(event.completed);
            setJob((old) =>
              old?.id === done.id ? { ...done, title: old.title } : done,
            );
          } else
            setJob((old) =>
              old && !old.complete
                ? {
                    ...old,
                    complete: true,
                    error:
                      "The operation ended while disconnected. Check resource status.",
                  }
                : old,
            );
          refresh(false, event.active?.profile ?? null);
          break;
        }
        case "disconnected":
          flush();
          setOnline(false);
          setError(event.error);
          break;
        case "started":
          flush();
          setJob((old) =>
            old?.submitting && old.id === event.requestId
              ? { ...operation(event), title: old.title, requestId: old.id }
              : operation(event),
          );
          break;
        case "progress":
          if (!batch.length) frame = requestAnimationFrame(flush);
          batch.push(event);
          if (batch.length >= 400) flush();
          break;
        case "finished":
          flush();
          setRecovered(null);
          if (event.action === "switch") refresh(true, null);
          else if (!busy.current) refresh();
          setJob((old) =>
            old?.id === event.id
              ? {
                  ...old,
                  complete: true,
                  error: event.error,
                  cancelled: event.cancelled,
                  summary: event.data?.summary,
                  output: cleanOutput(event.data?.output),
                }
              : old,
          );
          break;
        case "admin_changed":
          setAdminChange((previous) => ({
            tokenRevision: event.token_revision ?? previous.tokenRevision,
          }));
          break;
        case "bindings_changed":
          setBindingRevision((revision) => revision + 1);
          break;
        case "status":
          if (event.error) setError(event.error);
          else if (profile.current === event.data?.profile)
            snapshot(event.data);
          break;
        case "logs":
          if (watcher.current === event.id)
            showLogs(event.id, event.data, event.error);
          break;
      }
    });
    socket.current = client;
    return () => {
      cancelAnimationFrame(frame);
      client.close();
    };
  }, []);
  async function cancel() {
    const operation = job.id;
    setJob((old) => ({ ...old, cancelling: true, cancelError: "" }));
    try {
      await socket.current.request({ action: "cancel", operation, names: [] });
    } catch (e) {
      setJob((old) =>
        old?.id === operation
          ? { ...old, cancelling: false, cancelError: e.cause ?? e.message }
          : old,
      );
    }
  }
  function showLogs(id, data, error) {
    setResult((old) =>
      old?.id === id
        ? {
            ...old,
            phase: error ? "Error" : "Done",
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
        action: "logs",
        names,
        profile: profile.current,
        log_offset: offset,
      });
      update((old) => {
        const merged = prependLogs(old, page);
        return merged
          ? { ...merged, loading: false }
          : { loading: false, pageError: "Logs changed. Try again." };
      });
    } catch (e) {
      update(() => ({
        loading: false,
        pageError: e.reconnecting ? null : (e.cause ?? e.message),
      }));
    }
  }
  const logName =
    panel === OUTPUT && result?.action === "logs" ? result.names[0] : null;
  const logID = logName && result.id;
  useEffect(() => {
    if (!online || !logName) return;
    watcher.current = logID;
    const client = socket.current;
    client
      .request(
        { action: "logs", names: [logName], profile: profile.current },
        logID,
      )
      .then((data) => showLogs(logID, data))
      .catch((e) => {
        // A new watch will resume this panel. Keep any loaded history.
        if (!e.reconnecting) showLogs(logID, null, e.cause ?? e.message);
      });
    return () => {
      watcher.current = null;
      client.request({ action: "unwatch", names: [] }).catch(() => {});
    };
  }, [logID, online, logName]);
  async function run(action, names = [], batch = false, task, nextProfile) {
    if (action === "logs") {
      setResult({
        id: crypto.randomUUID(),
        title: { key: "Logs", target: names[0] },
        names,
        action,
        phase: "In progress...",
        output: "",
      });
      setPanel(OUTPUT);
      return;
    }
    if (busy.current || activeJob || (batch && !names.length)) return;
    const title = {
      key: labels[action],
      name: task?.name,
      target: names.join(", ") || data.target,
      profiles:
        action === "switch" ? [profile.current, nextProfile] : undefined,
    };
    if (task && !confirm(formatTitle(title) + "?")) return;
    if (
      action === "down" &&
      !confirm(t("Stop managed resources in the current profile?"))
    )
      return;
    if (
      batch &&
      !confirm(
        t("{action} on {target}?", {
          action: t(labels[action]),
          target: data.target,
        }) +
          "\n" +
          names.join(", "),
      )
    )
      return;
    busy.current = true;
    setPending(title);
    const id = crypto.randomUUID();
    selectionRequest.current = batch || action === "down" ? id : null;
    setJob({
      ...operation({ id, action, names, profile: profile.current }),
      title,
      submitting: true,
    });
    setPanel(JOB);
    try {
      const data = await socket.current.request(
        {
          action,
          names,
          profile: profile.current,
          next_profile: nextProfile,
          task: task?.id,
        },
        id,
      );
      setJob((old) =>
        old?.id === id || old?.requestId === id
          ? {
              ...old,
              complete: true,
              error: null,
              summary: data.summary,
              output: cleanOutput(data.output),
            }
          : old,
      );
    } catch (e) {
      // The server owns accepted operations. Resolve them from the next handshake.
      if (e.reconnecting) return;
      setJob((old) =>
        old?.id === id || old?.requestId === id
          ? { ...old, complete: true, error: e.cause ?? e.message }
          : old,
      );
    } finally {
      busy.current = false;
      setPending("");
      if (action !== "switch") refresh();
    }
  }
  async function bind(name, binding) {
    if (busy.current || activeJob)
      throw new Error("Wait for the command to finish");
    busy.current = true;
    setPending("Updating binding");
    try {
      snapshot(
        await socket.current.request({
          action: "bind",
          names: [name],
          profile: profile.current,
          binding,
        }),
      );
      setChecked([]);
    } finally {
      busy.current = false;
      setPending("");
    }
  }
  const disabled = !!pending || !!error || !data || !online || activeJob;

  const scopeName = (id) => data.scopes?.find((s) => s.id === id)?.name || id;
  return {
    scopeName,
    bindingRevision,
    adminChange,
    data,
    error,
    pending: typeof pending === "string" ? t(pending) : formatTitle(pending),
    panel,
    setPanel,
    result,
    loadEarlier,
    socket,
    job: useNamedJob(job, data),
    recovered: useNamedJob(recovered, data),
    online,
    activeJob,
    refresh,
    cancel,
    run,
    bind,
    disabled,
  };
}
