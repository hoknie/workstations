import React, { useState } from "react";
import { ChevronDown, History, Square, Terminal } from "lucide-react";

import { stageName } from "#features/operations/stageName";
import { WaitReason } from "#features/operations/WaitReason";

import { t } from "#i18n";

import { Tone } from "#model/appearance";
import { logService, noticeProgress } from "#model/operationNotices";
import { JobStage, JobStatus } from "#model/operations";
import { actionName, date } from "#model/portal";

import "./OperationNotice.css";

export function OperationNotice({
  job,
  notice,
  entry,
  mark,
  markOnCollapse,
  cancel,
  history,
  logs,
  disabled,
}) {
  const { live, rows, count } = noticeProgress(job, entry);
  const [expanded, expand] = useState(null);
  const open =
    expanded ?? (live || (job.status === JobStatus.Failed && !notice?.read));
  const tone = live
    ? Tone.Orange
    : job.status === JobStatus.Succeeded
      ? Tone.Green
      : Tone.Red;
  return (
    <section className="operationNotice">
      <button
        className="pt-notice"
        aria-expanded={open}
        onClick={() => {
          expand(!open);
          // Keep details available while the unread filter is active.
          if (notice && !notice.read && (open || !markOnCollapse)) mark();
        }}
      >
        <b>
          {notice && !notice.read && <i />}
          {entry?.name || job.workspace} · {actionName(job.action)}
        </b>
        <span className="noticeLine" aria-live="polite">
          <span className={"phase " + tone}>
            {job.cancelling && live
              ? t("operations.cancelling")
              : actionName(job.status)}
          </span>
          {rows.length > 0 && (
            <strong>
              {count} / {rows.length}
            </strong>
          )}
        </span>
        <ChevronDown aria-hidden="true" />
        {live && rows.length > 0 && (
          <progress
            aria-label={t("operations.operationProgress")}
            value={count}
            max={rows.length}
          />
        )}
        <small>{date(notice?.created ?? job.created)}</small>
      </button>
      {open && (
        <div className="noticeDetails">
          {rows.length > 0 && (
            <div
              className="noticeResources"
              role="region"
              aria-label={t("common.resources")}
              tabIndex={0}
            >
              {rows.map((row) => (
                <div key={row.name} className="noticeLine">
                  <span>
                    {row.title}
                    <WaitReason wait={row.wait} />
                  </span>
                  {!row.wait && (
                    <strong
                      className={
                        row.stage === JobStage.Failed
                          ? Tone.Red
                          : row.done
                            ? Tone.Green
                            : Tone.Gray
                      }
                    >
                      {row.stage ? stageName(row.stage) : t("state.unknown")}
                    </strong>
                  )}
                  {logService(entry, job.profile, row.name) && (
                    <button
                      className="icon"
                      title={t("common.logs") + " " + row.title}
                      aria-label={t("common.logs") + " " + row.title}
                      onClick={() => {
                        expand(true);
                        if (notice && !notice.read && !markOnCollapse) mark();
                        logs(job, row.name);
                      }}
                    >
                      <Terminal />
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
          {job.error && <small role="alert">{String(job.error)}</small>}
          <div className="controls">
            <button onClick={history}>
              <History />
              {t("portal.activity")}
            </button>
            {live && (
              <button disabled={disabled || job.cancelling} onClick={cancel}>
                <Square />
                {t("common.cancel")}
              </button>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
