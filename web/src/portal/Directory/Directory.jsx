import React, { useState } from "react";
import { ChevronRight, LayoutGrid, List, Plus, Search } from "lucide-react";

import { ResourceRecords } from "#portal/ResourceRecords";
import { WorkspaceCard } from "#portal/WorkspaceCard";

import { Select } from "#ui/Select";

import { t } from "#i18n";

import { Op } from "#model/operations";
import { date, pathFor, searchable, sectionTitle } from "#model/portal";
import {
  Availability,
  DirectoryView,
  DrawerKind,
  Grouping,
  PortalPage,
  Risk,
  SortOrder,
} from "#model/portalTypes";

export function Directory({ ctx }) {
  const {
    entries,
    prefs,
    preferences,
    route: { page },
    me,
    show,
  } = ctx;
  const [query, search] = useState("");
  const [state, setState] = useState("");
  const [owner, group] = useState("");
  const [ids, select] = useState([]);
  const [grouping, by] = useState(Grouping.Organization);
  const [sort, order] = useState(SortOrder.Name);
  const compact = prefs.view === DirectoryView.List;
  const organization = (e) =>
    e.organization || me.organization || t("common.personal");
  const label = (e) =>
    grouping === Grouping.Environment
      ? e.environment || t("common.default")
      : organization(e);
  const inventory = page === PortalPage.Servers;
  const shown = entries
    .filter(
      (e) =>
        (page !== PortalPage.Favorites || prefs.favorites?.includes(e.id)) &&
        (!owner || owner === label(e)) &&
        searchable(e).includes(query.trim().toLowerCase()) &&
        (!state ||
          (state === Availability.Problems
            ? e.problems
            : state === Availability.Online
              ? !e.offline && e.data
              : e.offline)),
    )
    .sort((a, b) =>
      sort === SortOrder.Time
        ? (b.updated || 0) - (a.updated || 0)
        : sort === SortOrder.Issues
          ? b.problems - a.problems
          : a.name.localeCompare(b.name),
    );
  const labels = Array.from(new Set(entries.map(label))).sort();
  const selection = inventory
    ? undefined
    : {
        ids,
        toggle: (id) =>
          select(ids.includes(id) ? ids.filter((v) => v !== id) : [...ids, id]),
      };
  const targets = entries.filter((e) => ids.includes(e.id));
  const servers = new Map();
  if (inventory)
    for (const e of shown) {
      const key = JSON.stringify([e.organization_id, e.server_id || e.id]);
      if (!servers.has(key)) servers.set(key, []);
      servers.get(key).push(e);
    }
  return (
    <main className="pt-main">
      <div className="pt-heading">
        <h1>{sectionTitle(page)}</h1>
        <div className="controls">
          {!inventory && (
            <>
              <button
                className="icon"
                title={t("portal.cards")}
                aria-pressed={!compact}
                onClick={() => preferences({ view: DirectoryView.Cards })}
              >
                <LayoutGrid />
              </button>
              <button
                className="icon"
                title={t("portal.table")}
                aria-pressed={compact}
                onClick={() => preferences({ view: DirectoryView.List })}
              >
                <List />
              </button>
            </>
          )}
          {me.admin && (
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
      <div className="controls pt-filters">
        <label className="search">
          <Search />
          <input
            type="search"
            placeholder={t("portal.searchServers")}
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        </label>
        <Select
          aria-label={t("portal.groupBy")}
          value={grouping}
          onChange={(e) => {
            by(e.target.value);
            group("");
          }}
        >
          <option value={Grouping.Organization}>
            {t("portal.organizations")}
          </option>
          <option value={Grouping.Environment}>
            {t("common.environment")}
          </option>
        </Select>
        <Select
          aria-label={t("portal.filter")}
          value={owner}
          onChange={(e) => group(e.target.value)}
        >
          <option value="">{t("common.all")}</option>
          {labels.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </Select>
        <Select
          aria-label={t("portal.availability")}
          value={state}
          onChange={(e) => setState(e.target.value)}
        >
          <option value="">{t("portal.availability")}</option>
          <option value={Availability.Online}>{t("state.online")}</option>
          <option value={Availability.Offline}>{t("state.offline")}</option>
          <option value={Availability.Problems}>{t("common.problems")}</option>
        </Select>
        <Select
          aria-label={t("portal.sortBy")}
          value={sort}
          onChange={(e) => order(e.target.value)}
        >
          <option value={SortOrder.Name}>{t("common.name")}</option>
          <option value={SortOrder.Time}>{t("common.updatedAt")}</option>
          <option value={SortOrder.Issues}>{t("common.problems")}</option>
        </Select>
      </div>
      {targets.length > 0 && (
        <div className="controls pt-panel">
          <strong>
            {t("common.selected")} · {targets.length}
          </strong>
          {[Op.Start, Op.Stop, Op.Restart].map((action, i) => (
            <button
              key={action}
              disabled={targets.some(
                (e) =>
                  e.offline ||
                  e.organization_id ||
                  e.bulk === false ||
                  e.criticality === Risk.High ||
                  !e.data?.allowed?.includes(action),
              )}
              onClick={() => show({ type: DrawerKind.Bulk, targets, action })}
            >
              {[t("common.start"), t("common.stop"), t("common.restart")][i]}
            </button>
          ))}
          <button onClick={() => select([])}>{t("portal.clear")}</button>
        </div>
      )}
      {inventory
        ? [...servers].map(([id, rows]) => {
            const e = rows[0];
            return (
              <section key={id} className="pt-panel pt-section">
                <h3>
                  {e.name}
                  <small>
                    {[organization(e), e.server_id !== e.id && e.server_id]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                </h3>
                <p>
                  {[
                    e.owner !== e.name &&
                      e.owner !== organization(e) &&
                      e.owner,
                    e.environment,
                    e.platform,
                    ...(e.capabilities || []),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </p>
                {rows.map((row) => (
                  <details className="pt-disclosure" key={row.id}>
                    <summary>
                      <ChevronRight />
                      <strong>
                        {rows.length > 1 ? row.name : t("common.resources")}
                      </strong>
                      {row.data && (
                        <span className="phase gray">
                          {row.services.length}
                        </span>
                      )}
                      <small>
                        {row.offline
                          ? t("state.offline")
                          : !row.updated
                            ? t("portal.connecting")
                            : date(row.updated)}
                      </small>
                    </summary>
                    {row.data && !row.offline && (
                      <button
                        className="link"
                        onClick={() => ctx.route.go(pathFor(row.id))}
                      >
                        {t("portal.openWorkspace")}
                        {row.data.profile && <small>{row.data.profile}</small>}
                        <ChevronRight />
                      </button>
                    )}
                    <ResourceRecords entry={row} go={ctx.route.go} />
                  </details>
                ))}
              </section>
            );
          })
        : labels.map((s) => {
            const rows = shown.filter((e) => label(e) === s);
            if (!rows.length) return null;
            return (
              <section className="pt-section" key={s}>
                <h3>
                  {s} <small>{rows.length}</small>
                </h3>
                <div className={compact ? "pt-stack" : "pt-cards"}>
                  {rows.map((e) => (
                    <WorkspaceCard
                      key={e.id}
                      entry={e}
                      ctx={ctx}
                      compact={compact}
                      selection={selection}
                    />
                  ))}
                </div>
              </section>
            );
          })}
      {!shown.length && (
        <p className="empty">{t("portal.noMatchingWorkspaces")}</p>
      )}
    </main>
  );
}
