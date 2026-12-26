import React from "react";
import { CircleAlert, Search, SlidersHorizontal, X } from "lucide-react";

import { ActiveFilters } from "#pages/resources/ActiveFilters";
import { GroupActions } from "#pages/resources/GroupActions";
import { ResourceTable } from "#pages/resources/ResourceTable";
import { Sidebar } from "#pages/resources/Sidebar";

import { serverMessage, t } from "#i18n";

import { ActionScope } from "#model/resources";
import { active, filters } from "#model/status";
import {
  filterChoices,
  groups,
  matchesResource,
  tagMenu,
} from "#model/workspace";

import "./ResourceList.css";

export function ResourceList({ workspace, selection, inspect }) {
  const { data, error } = workspace;
  const {
    picks,
    query,
    setQuery,
    filter,
    setFilter,
    group,
    scope,
    tag,
    tags,
    checked,
    setChecked,
    reset,
  } = selection;
  const all = data.services;
  const choices = filterChoices(data);
  const selected = choices.filter((o) => picks.includes(o.key));
  // Group operations always address the complete group, even in a filtered view.
  const groupPicks = picks.filter((k) => k.startsWith("group:"));
  const shared = groupPicks.length === 1;
  const members = shared
    ? all.filter((row) =>
        matchesResource(row, { picks: groupPicks, query: "" }),
      )
    : all;
  const matches = all.filter((s) =>
    matchesResource(s, { kind: group, tag, tags, scope, query, picks }),
  );
  const visible = matches.filter(filters[filter]);
  const chosen = visible.filter((s) => checked.includes(s.name));
  const { scopeName } = workspace;
  const tagLabel =
    group && tag && tagMenu(data, group).find((t) => t.id === tag)?.name;
  const count = members.filter(active).length;
  return (
    <div className="layout">
      <Sidebar choices={choices} workspace={workspace} selection={selection} />
      <main className="resourceList">
        <div className="intro">
          <div>
            <h1>
              {(shared &&
                selected.find((item) => item.key === groupPicks[0])?.name) ||
                (selected.length === 1 &&
                  (selected[0].name || t(groups[selected[0].kind]))) ||
                (selected.length > 1 && t("common.resources")) ||
                tagLabel ||
                t(groups[group]) ||
                (scope && scopeName(scope)) ||
                t("common.allResources")}
            </h1>
            <p>
              {data.preview
                ? t("resources.exampleResources") + " - " + members.length
                : t("resources.countOfTotalRunning", {
                    count,
                    total: members.length,
                  })}{" "}
              <span>-</span> {t("common.environment")} -{" "}
              {scopeName(shared ? data.target : scope || data.target)}
            </p>
          </div>
          {!data.preview && (
            <div className="controls">
              <GroupActions
                workspace={workspace}
                members={members}
                scope={shared ? ActionScope.Group : ActionScope.Stack}
              />
            </div>
          )}
        </div>
        {data.preview && (
          <div className="tip">
            <SlidersHorizontal />
            <span>{t("profiles.exampleHint")}</span>
          </div>
        )}
        {(error || data.error) && (
          <p role="alert">
            <CircleAlert />
            {serverMessage(error || data.error)}
          </p>
        )}
        <ActiveFilters
          workspace={workspace}
          selection={selection}
          selected={selected}
          tagLabel={tagLabel}
          showReset={visible.length > 0}
        />
        <div className="toolbar">
          <div className="filters">
            {Object.entries(filters).map(([key, test]) => (
              <button
                key={key}
                aria-pressed={filter === key}
                onClick={() => setFilter(key)}
              >
                {t(key)}
                <small>{matches.filter(test).length}</small>
              </button>
            ))}
          </div>
          <label className="search">
            <Search />
            <input
              type="search"
              placeholder={t("resources.nameTagAddress")}
              aria-label={t("resources.findResource")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
        </div>
        {chosen.length > 0 && (
          <div className="batch controls">
            <strong>
              {t("common.selected")} - {chosen.length}
            </strong>
            <GroupActions workspace={workspace} members={chosen} />
            <button
              aria-label={t("resources.clearSelection")}
              onClick={() => setChecked([])}
            >
              <X />
            </button>
          </div>
        )}

        <ResourceTable
          workspace={workspace}
          selection={selection}
          visible={visible}
          inspect={inspect}
        />
        {!visible.length && (
          <div className="empty">
            {t("resources.noResourcesFound")}
            <button onClick={() => reset()}>
              {t("resources.resetFilters")}
            </button>
          </div>
        )}
      </main>
    </div>
  );
}
