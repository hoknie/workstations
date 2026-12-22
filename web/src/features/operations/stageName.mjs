import { t } from "#i18n";

import { describe } from "#model/status";

export const stages = {
  queued: "Queued",
  preparing: "Preparing",
  starting: "Starting",
  waiting: "Waiting for readiness",
  running: "Running",
  stopping: "Stopping",
  stopped: "Stopped",
  failed: "Error",
  cancelled: "Cancelled",
  skipped: "Skipped",
  done: "Done",
  hook: "Preparing",
  launch: "Starting process",
};

export function stageName(stage) {
  return Object.hasOwn(stages, stage) ? t(stages[stage]) : describe(stage);
}
