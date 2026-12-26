import React, { useState } from "react";
import { ChevronRight, LayoutGrid, List, Plus, Search } from "lucide-react";

import { ResourceRecords } from "#portal/ResourceRecords";
import { WorkspaceCard } from "#portal/WorkspaceCard";

import { Select } from "#ui/Select";

import { t } from "#i18n";

import { date, pathFor, searchable, sectionTitle } from "#model/portal";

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
  const [grouping, by] = useState("organization");
  const [sort, order] = useState("name");
  const compact = prefs.view === "list";
  const organization = (e) =>
    e.organization || me.organization || t("common.personal");
  const label = (e) =>
    grouping === "environment"
      ? e.environment || t("common.default")
      : organization(e);
  const inventory = page === "servers";
  const shown = entries
    .filter(
      (e) =>
        (page !== "favorites" || prefs.favorites?.includes(e.id)) &&
        (!owner || owner === label(e)) &&
        searchable(e).includes(query.trim().toLowerCase()) &&
        (!state ||
          (state === "problems"
            ? e.problems
            : state === "online"
              ? !e.offline && e.data
              : e.offline)),
    )
    .sort((a, b) =>
      sort === "time"
        ? (b.updated || 0) - (a.updated || 0)
        : sort === "issues"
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
                onClick={() => preferences({ view: "cards" })}
              >
                <LayoutGrid />
              </button>
              <button
                className="icon"
                title={t("portal.table")}
                aria-pressed={compact}
                onClick={() => preferences({ view: "list" })}
              >
                <List />
              </button>
            </>
          )}
          {me.admin && (
            <button className="primary" onClick={() => show({ type: "edit" })}>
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
          <option value="organization">{t("portal.organizations")}</option>
          <option value="environment">{t("common.environment")}</option>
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
          <option value="online">{t("state.online")}</option>
          <option value="offline">{t("state.offline")}</option>
          <option value="problems">{t("common.problems")}</option>
        </Select>
        <Select
          aria-label={t("portal.sortBy")}
          value={sort}
          onChange={(e) => order(e.target.value)}
        >
          <option value="name">{t("common.name")}</option>
          <option value="time">{t("common.updatedAt")}</option>
          <option value="issues">{t("common.problems")}</option>
        </Select>
      </div>
      {targets.length > 0 && (
        <div className="controls pt-panel">
          <strong>
            {t("common.selected")} · {targets.length}
          </strong>
          {["start", "stop", "restart"].map((action, i) => (
            <button
              key={action}
              disabled={targets.some(
                (e) =>
                  e.offline ||
                  e.organization_id ||
                  e.bulk === false ||
                  e.criticality === "high" ||
                  !e.data?.allowed?.includes(action),
              )}
              onClick={() => show({ type: "bulk", targets, action })}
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
