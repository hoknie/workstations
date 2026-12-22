import React from "react";

import { Badge } from "#ui/Badge";

import { serverMessage } from "#i18n";

import { describe, status, tone } from "#model/status";

export function ResourceBadge({ s }) {
  return (
    <Badge
      tone={tone(s)}
      title={
        serverMessage(s.detail) ||
        serverMessage(describe(s.status)) ||
        describe(status(s))
      }
    >
      {describe(status(s))}
    </Badge>
  );
}
