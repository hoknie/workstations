import React from "react";

import { ConfirmationDialog } from "#ui/ConfirmationDialog";

import { useDrawerRequest } from "#hooks/useDrawerRequest";

import { t } from "#i18n";

export function WorkspaceRemoval({ ctx, entry, close }) {
  const { busy, message, send } = useDrawerRequest({
    refresh: ctx.refresh,
    close,
  });
  return (
    <ConfirmationDialog
      title={t("portal.removeFromPortal")}
      label={t("common.remove")}
      requiredName={entry.name}
      busy={busy}
      close={close}
      confirm={() =>
        send(() =>
          ctx.api(
            (entry.reverse ? "/enrollments/" : "/workspaces/") +
              encodeURIComponent(entry.id),
            undefined,
            { method: "DELETE" },
          ),
        )
      }
    >
      <p>{t("portal.removeHint")}</p>
      {message && <p role="alert">{message}</p>}
    </ConfirmationDialog>
  );
}
