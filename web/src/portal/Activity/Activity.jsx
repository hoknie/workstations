import React, { useEffect, useState } from "react";
import { Check, ChevronLeft, ChevronRight, OctagonX } from "lucide-react";

import { FeedError } from "#features/portal/FeedError";

import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";
import { SearchField } from "#ui/SearchField";

import { t } from "#i18n";

import { PermissionAction } from "#model/accessTypes";
import { Tone } from "#model/appearance";
import { JobStatus } from "#model/operations";
import { actionName, actorName, date, openStatuses } from "#model/portal";

import "./Activity.css";

const pageSize = 20;

export function Activity({ ctx, preview, entries = ctx.entries, workspace }) {
  const { operations, api, refresh, errors } = ctx;
  const [selected, choose] = useState(null);
  const [reason, setReason] = useState("");
  const [error, fail] = useState("");
  const [pending, wait] = useState(false);
  const [query, search] = useState("");
  const [page, setPage] = useState(1);
  const catalog = new Map(entries.map((entry) => [entry.id, entry]));
  const workspaceName = (o) => catalog.get(o.workspace)?.name || o.workspace;
  const resourceName = (o) =>
    catalog.get(o.workspace)?.services?.find((s) => s.name === o.resource)
      ?.title || o.resource?.replace(/^i:/, "");
  const matches = operations.filter(
    (o) =>
      (!workspace || o.workspace === workspace) &&
      (!preview || entries.some((e) => e.id === o.workspace)) &&
      [
        o.action,
        o.actor,
        o.workspace,
        o.resource,
        o.status,
        workspaceName(o),
        resourceName(o),
      ]
        .join(" ")
        .toLowerCase()
        .includes(query.toLowerCase()),
  );
  const pages = Math.max(1, Math.ceil(matches.length / pageSize));
  const current = Math.min(page, pages);
  const rows = preview
    ? matches.slice(0, 6)
    : matches.slice((current - 1) * pageSize, current * pageSize);
  const active = matches.find((o) => o.id === selected);
  useEffect(() => {
    if (selected && !active) choose(null);
  }, [selected, active]);
  async function send(action) {
    fail("");
    wait(true);
    try {
      await api("/operations/" + encodeURIComponent(selected) + "/" + action, {
        reason,
      });
      choose((current) => (current === selected ? null : current));
      refresh();
    } catch (e) {
      fail(e.message);
    } finally {
      wait(false);
    }
  }
  const feed = (
    <div className="uiCard">
      {errors.operations && (
        <FeedError error={errors.operations} retry={refresh} />
      )}
      {rows.map((o) => (
        <button
          className="pt-row"
          key={o.id}
          disabled={pending}
          onClick={() => {
            fail("");
            choose(o.id);
            setReason("");
          }}
        >
          <i
            className={
              o.status === JobStatus.Succeeded
                ? Tone.Green
                : openStatuses.includes(o.status)
                  ? Tone.Orange
                  : Tone.Red
            }
          />
          <strong>{workspaceName(o)}</strong>
          <span>
            {actionName(o.action)} {resourceName(o)}
          </span>
          <small title={o.actor}>{actorName(o.actor)}</small>
          <span>{actionName(o.status)}</span>
          <small>{date(o.created)}</small>
        </button>
      ))}
      {!matches.length && !errors.operations && (
        <EmptyState>
          {query ? t("common.noMatches") : t("portal.noActivityYet")}
        </EmptyState>
      )}
      {active && (
        <Drawer
          title={actionName(active.action)}
          close={() => {
            if (!pending) choose(null);
          }}
        >
          <h3>
            {workspaceName(active)} ·{" "}
            {resourceName(active) || t("common.entireStack")}
          </h3>
          <p>
            {actorName(active.actor)} · {date(active.created)} ·{" "}
            {actionName(active.status)}
          </p>
          {error && <p role="alert">{error}</p>}
          {errors.operations && (
            <FeedError error={errors.operations} retry={refresh} />
          )}
          {active.error && <p role="alert">{String(active.error)}</p>}
          {active.output && <pre>{active.output}</pre>}
          {openStatuses.includes(active.status) && (
            <>
              <label className="uiField">
                {t("portal.reason")}
                <input
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                />
              </label>
              {active.status === JobStatus.AwaitingApproval &&
                active.actor !== ctx.me.id && (
                  <button
                    disabled={pending || !!errors.operations}
                    className="primary"
                    onClick={() => send(PermissionAction.Approve)}
                  >
                    <Check />
                    {t("portal.approve")}
                  </button>
                )}
              <button
                disabled={pending || !!errors.operations}
                onClick={() => send(PermissionAction.Cancel)}
              >
                <OctagonX />
                {t("common.cancel")}
              </button>
            </>
          )}
        </Drawer>
      )}
    </div>
  );
  return preview ? (
    feed
  ) : (
    <main className="pt-main">
      <div className="pt-heading">
        <h1>{t("portal.activity")}</h1>
        <SearchField
          placeholder={t("common.search")}
          value={query}
          onChange={(e) => {
            search(e.target.value);
            setPage(1);
          }}
        />
      </div>
      {feed}
      {pages > 1 && (
        <div className="pt-pagination">
          <button
            className="icon"
            title={t("common.previousPage")}
            aria-label={t("common.previousPage")}
            disabled={current === 1}
            onClick={() => setPage(current - 1)}
          >
            <ChevronLeft />
          </button>
          <span role="status">
            {t("common.pageOf", { page: current, total: pages })}
          </span>
          <button
            className="icon"
            title={t("common.nextPage")}
            aria-label={t("common.nextPage")}
            disabled={current === pages}
            onClick={() => setPage(current + 1)}
          >
            <ChevronRight />
          </button>
        </div>
      )}
    </main>
  );
}
