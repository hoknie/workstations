import React, { useEffect, useMemo, useRef } from "react";
import { ChevronRight, FileCode2 } from "lucide-react";

import { Activity } from "#portal/Activity";
import { ResourceRecords } from "#portal/ResourceRecords";

import { App } from "#app/App";

import { Confirmation } from "#ui/Confirmation";

import { useConfirmation } from "#hooks/useConfirmation";

import { t } from "#i18n";

import { resourceWaits } from "#model/operationNotices";
import { date, pathFor, portalKey, readSaved } from "#model/portal";
import { DrawerKind, PortalPage } from "#model/portalTypes";

import { workspaceTransport } from "#api/portalWorkspace";

export function Workspace({ ctx }) {
  const { me, current: entry, route, api, show, refresh } = ctx;
  const watcher = useRef();
  const latest = useRef(entry);
  latest.current = entry;
  const context = useMemo(
    () => ({}),
    [
      route.path,
      entry.id,
      entry.name,
      entry.criticality,
      entry.offline,
      entry.data?.profile,
    ],
  );
  const confirmation = useConfirmation(context, false, 60000);
  const { question } = confirmation;
  const transport = useMemo(
    () =>
      workspaceTransport({
        entry,
        me,
        api,
        refresh,
        reportFailure: (failure) =>
          ctx.reportFailure({ ...failure, workspace: entry.id }),
        go: route.go,
        observe(fn) {
          watcher.current = fn;
          if (!latest.current.offline) fn(latest.current.data);
          return () => {
            watcher.current = null;
          };
        },
        ask: ({ title, name, targets, high, queue }) =>
          confirmation.ask({
            title,
            name,
            requiredName: high ? name : undefined,
            targets: targets?.map((id) => ({ id, name: id })),
            label: queue ? t("portal.addToQueue") : t("common.confirm"),
          }),
      }),
    [entry.id, entry.name, entry.criticality],
  );
  useEffect(() => {
    if (!entry.offline) watcher.current?.(entry.data);
  }, [entry.data]);
  useEffect(() => {
    if (!entry.data) return;
    const saved = readSaved(
      portalKey(me, ["page", entry.id]),
      null,
      "sessionStorage",
    );
    if (saved?.path === route.path && saved.scroll) {
      const frame = requestAnimationFrame(() =>
        window.scrollTo(0, saved.scroll),
      );
      return () => cancelAnimationFrame(frame);
    }
  }, [!!entry.data, route.path]);
  if (entry.offline)
    return (
      <main className="pt-main">
        <h1>{entry.name}</h1>
        <div className="tip">
          {t("state.offline")} · {t("common.updatedAt")} {date(entry.updated)}
          <button onClick={refresh}>{t("common.retry")}</button>
          {me.admin && !entry.organization_id && (
            <button onClick={() => show({ type: DrawerKind.Edit, entry })}>
              {t("common.edit")}
            </button>
          )}
        </div>
        {entry.data && (
          <div className="uiCard">
            {entry.data.profile}
            <ResourceRecords entry={entry} go={ctx.route.go} />
          </div>
        )}
      </main>
    );
  if (route.view === PortalPage.Activity)
    return (
      <>
        <button className="pt-back" onClick={() => route.go(pathFor(entry.id))}>
          {t("common.resources")}
          <ChevronRight />
        </button>
        <Activity ctx={ctx} workspace={entry.id} />
      </>
    );
  return (
    <div className="pt-workspace">
      {((me.admin && !entry.organization_id && me.workspace_edit) ||
        entry.data?.allowed?.includes(DrawerKind.Config)) && (
        <button
          className="pt-config"
          onClick={() => show({ type: DrawerKind.Config, entry })}
        >
          <FileCode2 />
          {t("portal.configuration")}
        </button>
      )}
      <App
        key={transport.scope}
        portal={transport}
        waits={
          ctx.errors.operations
            ? undefined
            : resourceWaits(ctx.notices.active, entry)
        }
      />
      <Confirmation request={confirmation}>
        <strong>
          {question?.name} ·{" "}
          {entry.environment || entry.data?.profile || t("common.default")}
        </strong>
      </Confirmation>
    </div>
  );
}
