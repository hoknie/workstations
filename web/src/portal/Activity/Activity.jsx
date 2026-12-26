import React, { useState } from "react";
import { Check, OctagonX } from "lucide-react";

import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";

import { t } from "#i18n";

import { PermissionAction } from "#model/accessTypes";
import { Tone } from "#model/appearance";
import { JobStatus } from "#model/operations";
import { actionName, actorName, date, openStatuses } from "#model/portal";

export function Activity({ ctx, preview, entries = ctx.entries, workspace }) {
  const { operations, api, status, refresh } = ctx;
  const [selected, choose] = useState(null);
  const [reason, setReason] = useState("");
  const [pending, wait] = useState(false);
  const [query, search] = useState("");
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
  const active = matches.find((o) => o.id === selected);
  async function send(action) {
    wait(true);
    try {
      await api("/operations/" + encodeURIComponent(selected) + "/" + action, {
        reason,
      });
      choose(null);
      refresh();
    } catch (e) {
      status(e.message);
    } finally {
      wait(false);
    }
  }
  const feed = (
    <div className="pt-panel">
      {(preview ? matches.slice(0, 6) : matches).map((o) => (
        <button
          className="pt-row"
          key={o.id}
          onClick={() => {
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
      {!matches.length && <EmptyState>{t("portal.noActivityYet")}</EmptyState>}
      {active && (
        <Drawer title={actionName(active.action)} close={() => choose(null)}>
          <h3>
            {workspaceName(active)} ·{" "}
            {resourceName(active) || t("common.entireStack")}
          </h3>
          <p>
            {actorName(active.actor)} · {date(active.created)} ·{" "}
            {actionName(active.status)}
          </p>
          {active.error && <p role="alert">{String(active.error)}</p>}
          {active.output && <pre>{active.output}</pre>}
          {openStatuses.includes(active.status) && (
            <>
              <label className="pt-field">
                {t("portal.reason")}
                <input
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                />
              </label>
              {active.status === JobStatus.AwaitingApproval &&
                active.actor !== ctx.me.id && (
                  <button
                    disabled={pending}
                    className="primary"
                    onClick={() => send(PermissionAction.Approve)}
                  >
                    <Check />
                    {t("portal.approve")}
                  </button>
                )}
              <button
                disabled={pending}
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
        <label className="search">
          <input
            type="search"
            placeholder={t("common.search")}
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        </label>
      </div>
      {feed}
    </main>
  );
}
