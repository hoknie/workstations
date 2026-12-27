import { useEffect, useMemo, useRef, useState } from "react";
import { parseDocument } from "yaml";

import { t } from "#i18n";

import { configurationDiff, portalConfigIssue } from "#model/portalConfig";

const Phase = Object.freeze({
  Loading: "loading",
  Ready: "ready",
  Submitting: "submitting",
  Reloading: "reloading",
  Failed: "failed",
});
const workspaceFields = ["name", "default_profile", "ui.port"];
const portalFields = [
  "organization",
  "max_parallel_operations",
  "intervals.active",
  "intervals.background",
  "intervals.offline",
  "intervals.heartbeat",
  "intervals.reconnect",
];
export function usePortalConfig(ctx, workspace) {
  const path =
    (workspace ? "/workspaces/" + encodeURIComponent(workspace) : "") +
    "/config";
  const [value, set] = useState("");
  const [current, update] = useState(null);
  const [versions, history] = useState([]);
  const [error, fail] = useState("");
  const [checked, review] = useState(false);
  const [phase, setPhase] = useState(Phase.Loading);
  const [restore, restoreFrom] = useState("");
  const [compare, against] = useState("");
  const { api } = ctx;
  const retry = phase === Phase.Failed;
  async function load(signal, afterSave) {
    setPhase(afterSave ? Phase.Reloading : Phase.Loading);
    try {
      const result = await api(path, undefined, { signal });
      if (signal.aborted) return;
      history([]);
      update(result);
      set(result.yaml);
      setPhase(Phase.Ready);
      fail("");
      api(path + "/history", undefined, { signal })
        .then((rows) => {
          if (!signal.aborted) history(rows);
        })
        .catch(() => {});
    } catch (error) {
      if (!signal.aborted) {
        fail(error);
        setPhase(Phase.Failed);
      }
    }
  }
  const controller = useRef(null);
  function reload(afterSave = false) {
    controller.current?.abort();
    controller.current = new AbortController();
    return load(controller.current.signal, afterSave);
  }
  useEffect(() => {
    reload();
    return () => controller.current.abort();
  }, [path]);

  const keys = workspace ? workspaceFields : portalFields;
  const doc = useMemo(() => parseDocument(value), [value]);
  function edit(next, revision = "") {
    restoreFrom(revision);
    review(false);
    set(next);
    fail("");
  }
  async function submit(check) {
    setPhase(Phase.Submitting);
    const signal = controller.current.signal;

    review(false);
    try {
      await api(path, {
        ...(restore ? { restore } : { yaml: value }),
        revision: current.revision,
        check,
      });
      if (signal.aborted) return;
      fail("");
      if (check) {
        review(true);
        setPhase(Phase.Ready);
      } else {
        ctx.status(t("common.saved"));
        edit(value);
        against("");
        await reload(true);
        ctx.refresh();
      }
    } catch (e) {
      if (signal.aborted) return;
      setPhase(Phase.Ready);
      fail(
        check && !workspace && e.status === 400
          ? new Error(portalConfigIssue(doc, portalFields))
          : e,
      );
    }
  }
  const base =
    versions.find((v) => String(v.revision) === compare)?.yaml ??
    current?.yaml ??
    "";

  return {
    submitting: phase === Phase.Submitting || phase === Phase.Reloading,
    error,
    current,
    versions,
    checked,
    busy: phase !== Phase.Ready,
    restore,
    compare,
    against,
    keys,
    doc,
    value,
    edit,
    submit,
    base,
    fail,
    retry,
    reload: () => reload(),
    dirty: !retry && !!current && (!!restore || value !== current.yaml),
    diff: useMemo(
      () => compare && configurationDiff(base, value),
      [base, value, compare],
    ),
  };
}
