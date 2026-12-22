import React from "react";
import { Handle, Position } from "@xyflow/react";
import { Box, Layers } from "lucide-react";

import { ResourceBadge } from "#features/resources/ResourceBadge";

import { t } from "#i18n";

import "./ResourceNode.css";

export function ResourceNode({ data }) {
  const { row, inspect, incoming, outgoing } = data;
  const Icon = row.kind === "app" ? Box : Layers;
  return (
    <>
      {incoming && <Handle type="target" position={Position.Left} />}
      <button
        className={"mapCard mapCard-" + row.kind}
        onClick={() => inspect(row.name)}
        title={t("Details") + " - " + row.name}
        aria-label={t("Details") + " - " + row.name}
      >
        <Icon />
        <strong>{row.title || row.name}</strong>
        <ResourceBadge s={row} />
      </button>
      {outgoing && <Handle type="source" position={Position.Right} />}
    </>
  );
}
