import React from "react";
import { Box, Layers } from "lucide-react";

import { iconFor } from "#features/resources/icons";
import { ResourceBadge } from "#features/resources/ResourceBadge";

import { Record } from "#ui/Record";

import { t } from "#i18n";

import { pathFor } from "#model/portal";

export function ResourceRecords({ entry, go }) {
  return entry.services.map((s) => {
    const title = s.title || s.name.replace(/^i:/, "");
    const meta = [
      title !== s.name && s.name,
      s.ports?.length > 0 && t("common.ports") + " " + s.ports.join(", "),
      s.dependencies?.length > 0 &&
        t("common.dependencies") + " " + s.dependencies.join(", "),
    ]
      .filter(Boolean)
      .join(" · ");
    return (
      <Record
        key={s.name}
        icon={iconFor(s.icon, s.kind === "app" ? Box : Layers)}
        title={title}
        meta={meta}
        href={
          entry.offline ? undefined : pathFor(entry.id, "resources", s.name)
        }
        navigate={go}
      >
        <ResourceBadge s={s} />
      </Record>
    );
  });
}
