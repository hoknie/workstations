import React, { useEffect, useMemo, useRef, useState } from "react";
import { ChevronRight, FileCode2 } from "lucide-react";

import { Activity } from "#portal/Activity";
import { ResourceRecords } from "#portal/ResourceRecords";

import { App } from "#app/App";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

import { date, pathFor, portalKey, readSaved } from "#model/portal";
import { DrawerKind, PortalPage } from "#model/portalTypes";

import { workspaceTransport } from "#api/portalWorkspace";

export function Workspace({ ctx }) {
  const { me, current: entry, route, api, show, refresh } = ctx;
  const watcher = useRef();
  const [question, set] = useState(null);
  const [value, change] = useState("");
  function answer(choice) {
    question?.resolve(choice);
    set(null);
  }
  const transport = useMemo(
    () =>
      workspaceTransport({
        entry,
        me,
        api,
        refresh,
        go: route.go,
        observe(fn) {
          watcher.current = fn;
          return () => {
            watcher.current = null;
          };
        },
        ask: (options) =>
          new Promise((resolve) => {
            change("");
            set({ ...options, resolve });
          }),
      }),
    [entry.id, entry.name, entry.criticality],
  );
  useEffect(() => {
    if (!entry.offline) watcher.current?.(entry.data);
  }, [entry.data]);
  useEffect(() => {
    if (!question) return;
    const timer = setTimeout(() => answer(false), 60000);
    return () => {
      clearTimeout(timer);
      question.resolve(false);
    };
  }, [question]);
  useEffect(() => {
    answer(false);
  }, [route.path, entry.offline, entry.data?.profile]);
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
          <div className="pt-panel">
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
      <App key={transport.scope} portal={transport} />
      {question && (
        <Drawer centered title={question.title} close={() => answer(false)}>
          <strong>
            {question.name} ·{" "}
            {entry.environment || entry.data?.profile || t("common.default")}
          </strong>
          {question.targets?.length > 0 && <p>{question.targets.join(", ")}</p>}
          {question.high && (
            <label className="pt-field">
              {t("portal.typeNameToConfirm", { name: question.name })}
              <input
                autoComplete="off"
                value={value}
                onChange={(e) => change(e.target.value)}
              />
            </label>
          )}
          <div className="controls">
            <button onClick={() => answer(false)}>{t("common.cancel")}</button>
            <button
              className="primary"
              disabled={question.high && value !== question.name}
              onClick={() => answer(true)}
            >
              {question.queue ? t("portal.addToQueue") : t("common.confirm")}
            </button>
          </div>
        </Drawer>
      )}
    </div>
  );
}
