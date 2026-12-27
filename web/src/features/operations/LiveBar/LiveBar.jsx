import React from "react";
import { Activity, ChevronRight, Square } from "lucide-react";

import { stageName } from "#features/operations/stageName";

import { serverMessage, t } from "#i18n";

import { formatTitle } from "#model/operation";
import { Op } from "#model/operations";

import "./LiveBar.css";

export function LiveBar({ job, open, cancel, online }) {
  if (!job || job.background || job.complete) return null;
  const cancellable = [Op.Switch, Op.Up, Op.Restart, Op.Action].includes(
    job.action,
  );
  return (
    <div className="liveBar">
      <button className="jobTitle" onClick={open} disabled={!open}>
        <Activity />
        <span>
          {formatTitle(job.title)}
          {job.latest && (
            <small>
              {job.label?.(job.latest.resource) ?? job.latest.resource} -{" "}
              {stageName(job.latest.stage)}
            </small>
          )}
        </span>
        {open && <ChevronRight />}
      </button>
      {cancellable && (
        <button
          className="cancelJob"
          onClick={cancel}
          disabled={!online || job.cancelling || job.submitting}
        >
          <Square />
          {job.cancelling ? t("operations.cancelling") : t("common.cancel")}
        </button>
      )}
      {!online && <small>{t("operations.disconnectedReconnecting")}</small>}
      {job.cancelError && (
        <small role="alert">{serverMessage(job.cancelError)}</small>
      )}
    </div>
  );
}
