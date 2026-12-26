import React, { useMemo, useState } from "react";
import { ChevronDown, Terminal } from "lucide-react";

import { LogView } from "#features/logs/LogView";
import { Stage } from "#features/operations/Stage";
import { stageName } from "#features/operations/stageName";

import { locale, serverMessage, t } from "#i18n";
import { DiagnosticCode } from "#i18n/messages";

import { Tone } from "#model/appearance";
import { parseLogs } from "#model/logs";
import { operationOutput } from "#model/operation";
import { JobStage } from "#model/operations";

import "./Timeline.css";

export function Timeline({ job, logs, canRead, showResult = true, forceStop }) {
  const [confirmed, setConfirmed] = useState(false);
  const label = job.label;
  const [filter, setFilter] = useState("");
  const rows = useMemo(() => {
    const rows = [];
    for (const e of job.events) {
      if (filter && e.resource !== filter) continue;
      const source = (label?.(e.resource) ?? e.resource) || "";
      const prefix = source ? source + " | " : "";
      if (e.stage === JobStage.Log && typeof e.message === "string") {
        for (const row of parseLogs(e.message))
          rows.push({
            ...row,
            time: row.time || e.time,
            number: rows.length + 1,
            source: source || row.source,
            raw: prefix + row.raw,
          });
      } else {
        const message = serverMessage(e.message) || stageName(e.stage);
        rows.push({
          source,
          number: rows.length + 1,
          time: e.time,
          level: "",
          message,
          raw: prefix + message,
        });
      }
    }
    return rows;
  }, [job.events, filter, locale, label]);
  const resources = Array.from(job.resources.values());
  const settled = resources.filter((e) =>
    [
      JobStage.Running,
      JobStage.Done,
      JobStage.Stopped,
      JobStage.Failed,
      JobStage.Cancelled,
    ].includes(e.stage),
  );
  const cancelled = job.cancelled;
  const output =
    showResult && job.events.length && job.summary
      ? operationOutput({
          ...job,
          summary: job.summary.filter((entry) => entry.output),
        })
      : operationOutput(job);
  return (
    <>
      {showResult && job.complete && (
        <p
          role="status"
          className={
            "phase " +
            (cancelled ? Tone.Gray : job.error ? Tone.Red : Tone.Green)
          }
        >
          <i />
          {cancelled
            ? t("state.cancelled")
            : job.error
              ? t("state.error")
              : t("state.done")}
        </p>
      )}
      {job.error && (
        <p role={cancelled ? "note" : "alert"}>{serverMessage(job.error)}</p>
      )}
      {forceStop && job.error?.code === DiagnosticCode.resource_in_use && (
        <div className="forceStop">
          <label>
            <input
              type="checkbox"
              checked={confirmed}
              onChange={(e) => setConfirmed(e.target.checked)}
            />
            {t("operations.forceStop")}
          </label>
          <p>{t("resources.dependentsWarning")}</p>
          <button disabled={!confirmed} onClick={() => forceStop(job.names)}>
            {t("common.stop")} - {job.title.target}
          </button>
        </div>
      )}
      {resources.length > 0 && (
        <details className="jobResources">
          <summary className="jobSummary">
            <strong>{t("common.resources")}</strong>
            {!job.complete && (
              <progress
                max={resources.length}
                value={settled.length}
                aria-label={t("operations.operationProgress")}
              />
            )}
            <span>
              {job.complete
                ? resources.length
                : t("common.countOfTotal", {
                    count: settled.length,
                    total: resources.length,
                  })}
            </span>
            <ChevronDown />
          </summary>
          <div className="steps">
            {Array.from(job.resources, ([resource, e]) => (
              <div className="step" key={resource}>
                {job.restored ? (
                  <span className="stepFilter">
                    {label?.(resource) ?? resource}
                  </span>
                ) : (
                  <button
                    className="stepFilter"
                    aria-pressed={filter === resource}
                    onClick={() =>
                      setFilter(filter === resource ? "" : resource)
                    }
                    title={t("operations.filterByResource")}
                  >
                    {label?.(resource) ?? resource}
                  </button>
                )}
                <Stage
                  stage={
                    job.complete &&
                    job.error &&
                    [JobStage.Queued, JobStage.Preparing].includes(e.stage)
                      ? JobStage.Skipped
                      : e.stage
                  }
                />
                {canRead(resource) && (
                  <button
                    className="icon"
                    title={
                      t("common.logs") + " " + (label?.(resource) ?? resource)
                    }
                    aria-label={
                      t("common.logs") + " " + (label?.(resource) ?? resource)
                    }
                    onClick={() => logs(resource)}
                  >
                    <Terminal />
                  </button>
                )}
              </div>
            ))}
          </div>
        </details>
      )}
      {filter && (
        <button onClick={() => setFilter("")}>
          {t("operations.showAllResources")}
        </button>
      )}
      {rows.length > 0 && <LogView rows={rows} total={rows.length} />}
      {output && <pre>{output}</pre>}
    </>
  );
}
