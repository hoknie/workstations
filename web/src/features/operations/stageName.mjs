import { t } from "#i18n";

import { describe } from "#model/status";

export const stages = {
  queued: "state.queued",
  preparing: "state.preparing",
  starting: "state.starting",
  waiting: "state.waiting",
  running: "state.running",
  stopping: "state.stopping",
  stopped: "state.stopped",
  failed: "state.error",
  cancelled: "state.cancelled",
  skipped: "state.skipped",
  done: "state.done",
  hook: "state.preparing",
  launch: "diagnostic.startingProcess",
};

export function stageName(stage) {
  return Object.hasOwn(stages, stage) ? t(stages[stage]) : describe(stage);
}
