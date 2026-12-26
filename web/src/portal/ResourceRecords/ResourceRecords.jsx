import React from "react";
import { Box, Layers } from "lucide-react";

import { iconFor } from "#features/resources/icons";
import { ResourceBadge } from "#features/resources/ResourceBadge";

import { Record } from "#ui/Record";

import { t } from "#i18n";

import { pathFor } from "#model/portal";
import { PortalPage } from "#model/portalTypes";
import { ResourceKind } from "#model/resources";
import { environmentName, methods, profileName } from "#model/workspace";

export function ResourceRecords({ entry, go }) {
  const { data } = entry;
  const profile = profileName(data, data?.profile);
  return entry.services.map((s) => {
    const title = s.title || s.name.replace(/^i:/, "");
    const environment =
      environmentName(data, s.scope || data?.target) || entry.environment;
    const control = methods[s.control] ? t(methods[s.control]) : s.control;
    const meta = [
      [t("common.environment"), environment],
      [t("common.control"), control],
      [t("common.profile"), profile.split(" · ")[0], profile],
      [t("common.ports"), s.ports?.join(", ")],
    ];
    return (
      <Record
        key={s.name}
        icon={iconFor(s.icon, s.kind === ResourceKind.App ? Box : Layers)}
        title={title}
        meta={
          <span className="resourceFacts">
            {meta.map(
              ([label, value, full]) =>
                value && (
                  <span key={label} title={full}>
                    {label} <b>{value}</b>
                  </span>
                ),
            )}
          </span>
        }
        href={
          entry.offline
            ? undefined
            : pathFor(entry.id, PortalPage.Resources, s.name)
        }
        navigate={go}
      >
        <ResourceBadge s={s} />
      </Record>
    );
  });
}
