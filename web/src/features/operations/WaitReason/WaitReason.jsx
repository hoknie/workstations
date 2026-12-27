import React from "react";
import { Clock3, TriangleAlert } from "lucide-react";

import { t } from "#i18n";

import { WaitKind } from "#model/operations";

import "./WaitReason.css";

function waitLabel(wait) {
  switch (wait.kind) {
    case WaitKind.Slot:
      return t("portal.waitSlot", { limit: wait.limit });
    case WaitKind.Consumers:
      return t("portal.waitConsumers");
    case WaitKind.Blocked:
      return t("portal.waitBlocked");
    case WaitKind.Dependencies:
      return t("portal.waitDependencies");
    default:
      return t("state.unknown");
  }
}

export function WaitReason({ wait }) {
  if (!wait) return null;
  const blocked = wait.kind === WaitKind.Blocked;
  const Icon = blocked ? TriangleAlert : Clock3;
  return (
    <small className={blocked ? "waitReason blocked" : "waitReason"}>
      <Icon aria-hidden="true" />
      <span>
        <strong>{waitLabel(wait)}</strong>
        {wait.resources.length > 0 && " · " + wait.resources.join(", ")}
      </span>
    </small>
  );
}
