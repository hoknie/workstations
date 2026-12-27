import React from "react";
import {
  Activity as Pulse,
  ArrowDown,
  ArrowUp,
  Box,
  ChevronDown,
  ChevronUp,
  CloudOff,
  FolderPlus,
  LayoutGrid,
  Plus,
  Settings2,
  TriangleAlert,
} from "lucide-react";

import { Activity } from "#portal/Activity";
import { WorkspaceCard } from "#portal/WorkspaceCard";

import { t } from "#i18n";

import { Tone } from "#model/appearance";
import { pathFor } from "#model/portal";
import { DrawerKind, PortalPage } from "#model/portalTypes";
import { filters } from "#model/status";

// These IDs are persisted in existing user preferences.
const Block = Object.freeze({
  Attention: "Attention needed",
  Favorites: "Favorites",
  Activity: "Recent activity",
});
const defaults = Object.values(Block);
const blockTitles = {
  [Block.Attention]: "portal.attentionNeeded",
  [Block.Favorites]: "portal.favorites",
  [Block.Activity]: "portal.recentActivity",
};
export function Overview({ ctx, entries }) {
  const { route, me, prefs, preferences, show } = ctx;
  const issues = entries.flatMap((e) =>
    e.offline
      ? [{ entry: e }]
      : e.services
          .filter(filters.Problems)
          .map((s) => ({ entry: e, service: s })),
  );
  const stats = [
    [LayoutGrid, t("common.workspaces"), entries.length, Tone.Gray],
    [
      Box,
      t("common.resources"),
      entries.reduce((a, e) => a + e.services.length, 0),
      Tone.Green,
    ],
    [
      TriangleAlert,
      t("common.problems"),
      issues.filter((i) => i.service).length,
      Tone.Orange,
    ],
    [
      CloudOff,
      t("state.offline"),
      entries.filter((e) => e.offline).length,
      Tone.Red,
    ],
  ];
  const favorites = entries.filter((e) => prefs.favorites?.includes(e.id));
  const blocks =
    prefs.blocks?.filter((key) => defaults.includes(key)) || defaults;
  const hidden = prefs.hidden || [];
  const collapsed = prefs.collapsed || [];
  const toggle = (rows, key) =>
    rows.includes(key) ? rows.filter((s) => s !== key) : [...rows, key];
  function move(index, direction) {
    const next = [...blocks];
    next.splice(index + direction, 0, next.splice(index, 1)[0]);
    preferences({ blocks: next });
  }
  return (
    <main className="pt-main">
      <div className="pt-heading">
        <h1>{t("common.overview")}</h1>
        <div className="controls">
          <details className="pt-customize">
            <summary aria-label={t("portal.customizeOverview")}>
              <Settings2 />
              {t("portal.customize")}
            </summary>
            <div className="uiCard">
              {blocks.map((key, index) => (
                <div className="pt-row" key={key}>
                  <label>
                    <input
                      type="checkbox"
                      checked={!hidden.includes(key)}
                      onChange={() =>
                        preferences({ hidden: toggle(hidden, key) })
                      }
                    />
                    {t(blockTitles[key])}
                  </label>
                  <button
                    className="icon"
                    title={t("portal.moveUp")}
                    disabled={!index}
                    onClick={() => move(index, -1)}
                  >
                    <ArrowUp />
                  </button>
                  <button
                    className="icon"
                    title={t("portal.moveDown")}
                    disabled={index === blocks.length - 1}
                    onClick={() => move(index, 1)}
                  >
                    <ArrowDown />
                  </button>
                </div>
              ))}
            </div>
          </details>
          {me.admin && route.page !== PortalPage.Organization && (
            <button
              className="primary"
              onClick={() => show({ type: DrawerKind.Edit })}
            >
              <Plus />
              {t("portal.addWorkspace")}
            </button>
          )}
        </div>
      </div>
      <div className="pt-stats">
        {stats.map(([Icon, name, num, tone]) => (
          <div className="uiCard" key={name}>
            <b className={"pt-symbol " + tone}>
              <Icon />
            </b>
            <div>
              <small>{name}</small>
              <h2>{num}</h2>
            </div>
          </div>
        ))}
      </div>
      {!entries.length && (
        <section className="uiCard pt-start">
          <div className="pt-symbol">
            <FolderPlus />
          </div>
          <h2>{t("portal.yourWorkspaceDirectory")}</h2>
          <p>{me.team ? t("portal.emptyTeam") : t("portal.welcome")}</p>
          <div className="controls">
            {me.admin && route.page !== PortalPage.Organization && (
              <button onClick={() => show({ type: DrawerKind.Edit })}>
                <Plus />
                {t("portal.addWorkspace")}
              </button>
            )}
            {!me.team && (
              <button onClick={() => route.go("/settings/organizations")}>
                {t("portal.organizationConnections")}
              </button>
            )}
          </div>
        </section>
      )}
      {entries.length > 0 &&
        blocks
          .filter((key) => !hidden.includes(key))
          .map((key) => {
            const shut = collapsed.includes(key);
            return (
              <section className="pt-section" key={key}>
                <div className="pt-heading">
                  <button
                    className="pt-section-title"
                    aria-expanded={!shut}
                    onClick={() =>
                      preferences({ collapsed: toggle(collapsed, key) })
                    }
                  >
                    {shut ? <ChevronDown /> : <ChevronUp />}
                    {key === Block.Favorites && !favorites.length
                      ? t("common.workspaces")
                      : t(blockTitles[key])}
                  </button>
                  {key !== Block.Attention && (
                    <button
                      onClick={() =>
                        route.go(
                          key === Block.Favorites
                            ? favorites.length
                              ? "/favorites"
                              : "/workspaces"
                            : "/activity",
                        )
                      }
                    >
                      {t("portal.viewAll")}
                    </button>
                  )}
                </div>
                {!shut &&
                  (key === Block.Favorites ? (
                    <div className="pt-cards">
                      {(favorites.length ? favorites : entries.slice(0, 3)).map(
                        (e) => (
                          <WorkspaceCard key={e.id} ctx={ctx} entry={e} />
                        ),
                      )}
                    </div>
                  ) : key === Block.Activity ? (
                    <Activity ctx={ctx} preview entries={entries} />
                  ) : (
                    <div className="uiCard">
                      {issues.length ? (
                        issues.map(({ entry, service }) => (
                          <button
                            className="pt-row"
                            key={JSON.stringify([entry.id, service?.name])}
                            onClick={() =>
                              route.go(
                                pathFor(
                                  entry.id,
                                  PortalPage.Resources,
                                  service?.name,
                                ),
                              )
                            }
                          >
                            <i className="red" />
                            <strong>{entry.name}</strong>
                            <span>{service?.title || service?.name}</span>
                            <small>
                              {service
                                ? t("common.problems")
                                : t("state.offline")}
                            </small>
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
                  ))}
              </section>
            );
          })}
    </main>
  );
}
