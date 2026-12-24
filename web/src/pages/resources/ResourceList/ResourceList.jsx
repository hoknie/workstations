import React from "react";
import {
  CircleAlert,
  Play,
  RotateCw,
  Search,
  SlidersHorizontal,
  Square,
  X,
} from "lucide-react";

import { ResourceTable } from "#pages/resources/ResourceTable";
import { Sidebar } from "#pages/resources/Sidebar";

import { serverMessage, t } from "#i18n";

import { active, filters, labels, running } from "#model/status";
import {
  can,
  filterChoices,
  groups,
  matchesResource,
  tagInfo,
  tagMenu,
} from "#model/workspace";

import "#pages/resources/tags.css";
import "./ResourceList.css";

export function ResourceList({ workspace, selection, inspect }) {
  const { data, error, disabled, run } = workspace;
  const {
    picks,
    pick,
    query,
    setQuery,
    filter,
    setFilter,
    group,
    scope,
    tag,
    tags,
    setCategory,
    setScope,
    checked,
    setChecked,
    reset,
  } = selection;
  const all = data.services;
  const choices = filterChoices(data);
  const selected = choices.filter((o) => picks.includes(o.key));
  const matches = all.filter((s) =>
    matchesResource(s, { kind: group, tag, tags, scope, query, picks }),
  );
  const visible = matches.filter(filters[filter]);
  const chosen = visible.filter((s) => checked.includes(s.name));
  const { scopeName } = workspace;
  const tagLabel =
    group && tag && tagMenu(data, group).find((t) => t.id === tag)?.name;
  const count = all.filter(active).length;
  return (
    <div className="layout">
      <Sidebar choices={choices} workspace={workspace} selection={selection} />
      <main>
        <div className="intro">
          <div>
            <h1>
              {(selected.length === 1 &&
                (selected[0].name || t(groups[selected[0].kind]))) ||
                (selected.length > 1 && t("Resources")) ||
                tagLabel ||
                t(groups[group]) ||
                (scope && scopeName(scope)) ||
                t("All resources")}
            </h1>
            <p>
              {data.preview
                ? t("Example resources") + " - " + all.length
                : t("{count} of {total} running", {
                    count,
                    total: all.length,
                  })}{" "}
              <span>-</span> {t("Environment")} -{" "}
              {scopeName(scope || data.target)}
            </p>
          </div>
          {!data.preview && (
            <div className="controls">
              <button
                disabled={
                  disabled ||
                  !all.some((s) => s.control !== "api" && can(s, "stop"))
                }
                onClick={() => run("down")}
              >
                <Square />
                {t("Stop all")}
              </button>
              <button
                className="primary"
                disabled={
                  disabled ||
                  !all.some(
                    (s) =>
                      can(s, "up") &&
                      s.control !== "api" &&
                      s.control !== "command",
                  )
                }
                onClick={() => run("up")}
              >
                <Play />
                {t("Start stack")}
              </button>
            </div>
          )}
        </div>
        {data.preview && (
          <div className="tip">
            <SlidersHorizontal />
            <span>
              {t(
                "Select a profile or change a resource binding. Commands and checks are disabled in this example.",
              )}
            </span>
          </div>
        )}
        {(error || data.error) && (
          <p role="alert">
            <CircleAlert />
            {serverMessage(error || data.error)}
          </p>
        )}
        {(picks.length > 0 || group || scope || filter !== "All" || query) && (
          <div className="activeTags">
            {selected.map((o) => (
              <button key={o.key} onClick={() => pick(o.key)}>
                {o.color && (
                  <span
                    className="tagDot"
                    style={{ backgroundColor: o.color }}
                  />
                )}
                {o.name || t(groups[o.kind])}
                <X />
              </button>
            ))}
            {group && (
              <button onClick={() => setCategory()}>
                {tags.length
                  ? "#" + tagInfo(data, group, tags[0]).name
                  : tagLabel || t(groups[group])}
                <X />
              </button>
            )}
            {scope && (
              <button onClick={() => setScope("")}>
                {scopeName(scope)}
                <X />
              </button>
            )}
            {!!visible.length && (
              <button className="link" onClick={reset}>
                {t("Reset filters")}
              </button>
            )}
          </div>
        )}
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
              placeholder={t("Name, tag, address...")}
              aria-label={t("Find resource")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
        </div>
        {chosen.length > 0 && (
          <div className="batch controls">
            <strong>
              {t("Selected")} - {chosen.length}
            </strong>
            {[
              ["up", Play],
              ["restart", RotateCw],
              ["stop", Square],
            ].map(([key, Icon]) => {
              const names = chosen
                .filter((s) => can(s, key) && (key === "up" || running(s)))
                .map((s) => s.name);
              return (
                <button
                  key={key}
                  disabled={disabled || !names.length}
                  onClick={() => run(key, names, true)}
                >
                  <Icon />
                  {t(labels[key])} ({names.length})
                </button>
              );
            })}
            <button
              aria-label={t("Clear selection")}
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
            {t("No resources found")}
            <button onClick={() => reset()}>{t("Reset filters")}</button>
          </div>
        )}
      </main>
    </div>
  );
}
