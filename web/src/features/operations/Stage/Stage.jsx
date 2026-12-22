import React from "react";

import { stageName } from "#features/operations/stageName";

import { Badge } from "#ui/Badge";

export function Stage({ stage }) {
  const tone = ["running", "done"].includes(stage)
    ? "green"
    : stage === "failed"
      ? "red"
      : ["queued", "cancelled", "stopped", "skipped"].includes(stage)
        ? "gray"
        : "orange";
  return <Badge tone={tone}>{stageName(stage)}</Badge>;
}
