import React from "react";

import { Diagram } from "#pages/map/Diagram";

export function ResourceMap({ workspace, inspect }) {
  const { data } = workspace;
  const key =
    "ws.map.scope." +
    JSON.stringify([data.workspace, data.profile, !!data.preview]);
  return (
    <Diagram
      key={key}
      storageKey={key}
      workspace={workspace}
      inspect={inspect}
    />
  );
}
