import React from "react";

import { Diagram } from "#pages/map/Diagram";
import { ActiveFilters } from "#pages/resources/ActiveFilters";
import { Sidebar } from "#pages/resources/Sidebar";

import { ResourceFilter } from "#model/resources";
import { filterChoices, matchesResource, tagMenu } from "#model/workspace";

export function ResourceMap({ workspace, selection, inspect }) {
  const { data } = workspace;
  const { picks, scope, group, tag, tags } = selection;
  const mapFilters = {
    ...selection,
    filter: ResourceFilter.All,
    query: "",
    reset: selection.resetShared,
  };
  const tagLabel =
    group && tag && tagMenu(data, group).find((item) => item.id === tag)?.name;
  const choices = filterChoices(data);
  const selected = choices.filter((item) => picks.includes(item.key));
  const rows = data.services.filter((row) =>
    matchesResource(row, { picks, scope, kind: group, tag, tags, query: "" }),
  );
  return (
    <div className="layout">
      <Sidebar choices={choices} workspace={workspace} selection={mapFilters} />
      <main className="mapPage">
        <Diagram
          key={JSON.stringify([scope, picks, group, tag, tags])}
          rows={rows}
          workspace={workspace}
          inspect={inspect}
        >
          <ActiveFilters
            workspace={workspace}
            selection={mapFilters}
            selected={selected}
            tagLabel={tagLabel}
          />
        </Diagram>
      </main>
    </div>
  );
}
