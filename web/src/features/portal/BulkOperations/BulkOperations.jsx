import React, { useState } from "react";

import { ConfirmationDialog } from "#ui/ConfirmationDialog";
import { Select } from "#ui/Select";

import { useDrawerRequest } from "#hooks/useDrawerRequest";

import { t } from "#i18n";

import { BulkStrategy } from "#model/operations";
import { actionName } from "#model/portal";

export function BulkOperations({ ctx, drawer, close }) {
  const { targets, action } = drawer;
  const [strategy, choose] = useState(BulkStrategy.Continue);
  const { message, busy, send } = useDrawerRequest({
    refresh: ctx.refresh,
    close,
  });
  return (
    <ConfirmationDialog
      requiredName="BULK"
      busy={busy}
      close={close}
      title={actionName(action)}
      label={actionName(action)}
      confirm={(value) =>
        send(() =>
          ctx.api("/operations/bulk", {
            action,
            workspaces: targets.map((r) => r.id),
            confirm: value,
            strategy,
          }),
        )
      }
    >
      {targets.map((row) => (
        <div className="uiStack" key={row.id}>
          <strong>
            {row.name} · {row.environment || t("common.default")}
          </strong>
          <small>{row.services.map((s) => s.title || s.name).join(", ")}</small>
        </div>
      ))}
      <Select value={strategy} onChange={(e) => choose(e.target.value)}>
        <option value={BulkStrategy.Continue}>
          {t("portal.continueIndependentOperations")}
        </option>
        <option value={BulkStrategy.Stop}>
          {t("portal.stopAtFirstError")}
        </option>
      </Select>
      {message && <p role="alert">{message}</p>}
    </ConfirmationDialog>
  );
}
