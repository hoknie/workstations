import React from "react";
import { Activity as Pulse } from "lucide-react";

import { t } from "#i18n";

import { pathFor } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

export function Issues({ issues, entries, route }) {
  return (
    <div className="uiCard">
      {issues.length ? (
        issues.map(({ entry, service }) => (
          <button
            className="pt-row"
            key={JSON.stringify([entry.id, service?.name])}
            onClick={() =>
              route.go(pathFor(entry.id, PortalPage.Resources, service?.name))
            }
          >
            <i className="red" />
            <strong>{entry.name}</strong>
            <span>{service?.title || service?.name}</span>
            <small>{service ? t("common.problems") : t("state.offline")}</small>
          </button>
        ))
      ) : (
        <p className="pt-row">
          <Pulse />
          {entries.every((e) => e.data)
            ? t("portal.noIssuesDetected")
            : t("portal.checkingWorkspaces")}
        </p>
      )}
    </div>
  );
}
