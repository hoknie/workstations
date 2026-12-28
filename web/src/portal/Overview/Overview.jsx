import React, { useState } from "react";
import {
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
import { Issues } from "#portal/Issues";
import { WorkspaceCard } from "#portal/WorkspaceCard";

import { t } from "#i18n";

import { Tone } from "#model/appearance";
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
export function Overview({ ctx, entries, showAll }) {
  const { route, me, prefs, preferences, show } = ctx;
  const issues = entries.flatMap((e) =>
    e.offline
      ? [{ entry: e }]
      : e.services
          .filter(filters.Problems)
          .map((s) => ({ entry: e, service: s })),
  );
  const [emptyOpen, setEmptyOpen] = useState(false);
  if (showAll)
    return (
      <main className="pt-main">
        <h1>{t("portal.attentionNeeded")}</h1>
        <Issues issues={issues} entries={entries} route={route} />
      </main>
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
  const destinations = {
    [Block.Attention]:
      route.page === PortalPage.Organization
        ? "/org/" + encodeURIComponent(route.id) + "/issues"
        : "/issues",
    [Block.Favorites]: favorites.length ? "/favorites" : "/workspaces",
    [Block.Activity]: "/activity",
  };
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
            const empty = key === Block.Attention && !issues.length;
            const shut = empty ? !emptyOpen : collapsed.includes(key);
            return (
              <section className="pt-section" key={key}>
                <div className="pt-heading">
                  <button
                    className="pt-section-title"
                    aria-expanded={!shut}
                    onClick={() =>
                      empty
                        ? setEmptyOpen(!emptyOpen)
                        : preferences({ collapsed: toggle(collapsed, key) })
                    }
                  >
                    {shut ? <ChevronDown /> : <ChevronUp />}
                    {key === Block.Favorites && !favorites.length
                      ? t("common.workspaces")
                      : t(blockTitles[key])}
                  </button>
                  {(key !== Block.Attention || issues.length > 5) && (
                    <button onClick={() => route.go(destinations[key])}>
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
                    <Issues
                      issues={issues.slice(0, 5)}
                      entries={entries}
                      route={route}
                    />
                  ))}
              </section>
            );
          })}
    </main>
  );
}
