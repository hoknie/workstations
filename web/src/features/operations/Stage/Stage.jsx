import React from "react";

import { stageName } from "#features/operations/stageName";

import { Badge } from "#ui/Badge";

import { Tone } from "#model/appearance";
import { JobStage } from "#model/operations";

export function Stage({ stage }) {
  const tone = [JobStage.Running, JobStage.Done].includes(stage)
    ? Tone.Green
    : stage === JobStage.Failed
      ? Tone.Red
      : [
            JobStage.Queued,
            JobStage.Cancelled,
            JobStage.Stopped,
            JobStage.Skipped,
          ].includes(stage)
        ? Tone.Gray
        : Tone.Orange;
  return <Badge tone={tone}>{stageName(stage)}</Badge>;
}
