import React from "react";

import { Badge } from "#ui/Badge";

import { serverMessage, t } from "#i18n";

import { Control, Health, ResourceState } from "#model/resources";
import { describe, status, tone } from "#model/status";

export function ResourceBadge({ s }) {
  const missing =
    s.control === Control.Compose && s.state === ResourceState.Unknown;
  const label = missing
    ? t("resources.dockerStatusUnavailable")
    : describe(status(s));
  return (
    <Badge
      tone={tone(s)}
      busy={
        s.health_pending ||
        status(s) === Health.Starting ||
        s.state === ResourceState.Restarting
      }
      title={
        (missing && t("resources.composeHint")) ||
        serverMessage(s.detail) ||
        serverMessage(describe(s.status)) ||
        label
      }
    >
      {label}
    </Badge>
  );
}
