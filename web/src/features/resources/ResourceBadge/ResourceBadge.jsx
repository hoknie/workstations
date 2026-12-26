import React from "react";

import { Badge } from "#ui/Badge";

import { serverMessage, t } from "#i18n";

import { describe, status, tone } from "#model/status";

export function ResourceBadge({ s }) {
  const missing = s.control === "compose" && s.state === "unknown";
  const label = missing
    ? t("resources.dockerStatusUnavailable")
    : describe(status(s));
  return (
    <Badge
      tone={tone(s)}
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
