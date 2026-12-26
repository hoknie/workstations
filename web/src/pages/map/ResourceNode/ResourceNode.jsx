import React from "react";
import { Handle, Position } from "@xyflow/react";
import { Box, Layers } from "lucide-react";

import { ResourceBadge } from "#features/resources/ResourceBadge";

import { t } from "#i18n";

import { ResourceKind } from "#model/resources";

import "./ResourceNode.css";

export function ResourceNode({ data }) {
  const { row, inspect, incoming, outgoing } = data;
  const Icon = row.kind === ResourceKind.App ? Box : Layers;
  return (
    <>
      {incoming.map((side) => (
        <Handle
          key={"in" + side}
          id={"in" + side}
          type="target"
          position={Position[side]}
        />
      ))}
      <button
        className={"mapCard mapCard-" + row.kind}
        onClick={() => inspect(row.name)}
        title={t("common.details") + " - " + row.name}
        aria-label={t("common.details") + " - " + row.name}
      >
        <Icon />
        <strong>{row.title || row.name}</strong>
        <ResourceBadge s={row} />
      </button>
      {outgoing.map((side) => (
        <Handle
          key={"out" + side}
          id={"out" + side}
          type="source"
          position={Position[side]}
        />
      ))}
    </>
  );
}
