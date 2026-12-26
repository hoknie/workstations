import { t } from "#i18n";

import { JobStage } from "#model/operations";
import { describe } from "#model/status";

export const stages = {
  [JobStage.Queued]: "state.queued",
  [JobStage.Preparing]: "state.preparing",
  [JobStage.Starting]: "state.starting",
  [JobStage.Waiting]: "state.waiting",
  [JobStage.Running]: "state.running",
  [JobStage.Stopping]: "state.stopping",
  [JobStage.Stopped]: "state.stopped",
  [JobStage.Failed]: "state.error",
  [JobStage.Cancelled]: "state.cancelled",
  [JobStage.Skipped]: "state.skipped",
  [JobStage.Done]: "state.done",
  [JobStage.Hook]: "state.preparing",
  [JobStage.Launch]: "diagnostic.startingProcess",
};

export function stageName(stage) {
  return Object.hasOwn(stages, stage) ? t(stages[stage]) : describe(stage);
}
