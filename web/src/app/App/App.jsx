import React, { useLayoutEffect, useState, useSyncExternalStore } from "react";
import { RefreshCw, Waypoints } from "lucide-react";

import { PageMenu, usePage } from "#app/PageMenu";
import { PortalLink } from "#app/PortalLink";

import { Admin } from "#pages/Admin";
import { Environments } from "#pages/Environments";
import { ResourceMap } from "#pages/map/ResourceMap";
import { ResourceDetail } from "#pages/resources/ResourceDetail";
import { ResourceList } from "#pages/resources/ResourceList";

import { ActivityButton } from "#features/activity/ActivityButton";
import { ActivityList } from "#features/activity/ActivityList";
import { Output } from "#features/logs/Output";
import { LiveBar } from "#features/operations/LiveBar";
import { Timeline } from "#features/operations/Timeline";

import { AppearanceControls } from "#ui/AppearanceControls";
import { Confirmation } from "#ui/Confirmation";
import { Drawer } from "#ui/Drawer";

import { useActivity } from "#hooks/useActivity";
import { filterKey, useFilters } from "#hooks/useFilters";
import { ACTIVITY, JOB, OUTPUT, useWorkspace } from "#hooks/useWorkspace";

import { locale, serverMessage, subscribeLanguage, t } from "#i18n";

import { Tone, View } from "#model/appearance";
import { formatTitle } from "#model/operation";
import { Op } from "#model/operations";
import { Control } from "#model/resources";
import { can } from "#model/workspace";

import "./App.css";

const currentLanguage = () => locale;

export function App({ token, portal, waits }) {
  const language = useSyncExternalStore(
    subscribeLanguage,
    currentLanguage,
    currentLanguage,
  );
  useLayoutEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  // A job already in progress on reload remains accessible in Activity history.
  const [resumedId] = useState(() =>
    portal ? null : sessionStorage.getItem("ws.resumeJob"),
  );
  const selection = useFilters();
  const workspace = { ...useWorkspace(token, selection, portal), waits };
  const {
    data,
    error,
    pending,
    panel,
    setPanel,
    result,
    socket,
    job,
    online,
    refresh,
    cancel,
    run,
  } = workspace;
  const [route, visit] = usePage(setPanel, portal);
  const historyItems = useActivity(workspace);
  const bar = (open) => (
    <LiveBar job={job} open={open} cancel={cancel} online={online} />
  );
  const openJob = () => setPanel(JOB);
  const all = data?.services || [];
  const selected = all.find((s) => s.name === route.resource);
  const inspect = (name) => visit(route.view, name);
  if (!data)
    return (
      <main className="loading">
        <div role="status">
          <Waypoints />
          {serverMessage(error) || t("common.connectingToWorkstation")}
        </div>
        {error && (
          <button onClick={() => refresh(true)}>{t("common.retry")}</button>
        )}
      </main>
    );
  return (
    <>
      <Confirmation request={workspace.confirmation} />
      <header className="uiHeader">
        {!portal && (
          <div className="brand">
            <b>
              <Waypoints />
            </b>
            Workstation
          </div>
        )}
        <PageMenu
          portal={portal}
          view={route.view}
          resource={route.resource}
          visit={visit}
        />
        <div className="project">
          <span>/</span>
          <span className="headerText" title={data.workspace || data.target}>
            {data.workspace || data.target}
          </span>
        </div>
        {data.mode && <small className="mode">{t(data.mode)}</small>}
        {data.preview && <span className="demo">{t("common.preview")}</span>}
        <div className="live" role="status">
          <i
            className={error ? Tone.Red : pending ? Tone.Orange : Tone.Green}
          />
          <span className="headerText">
            {error
              ? t("common.disconnected")
              : pending ||
                t("common.updatedAt") +
                  " " +
                  data.time.toLocaleTimeString(language)}
          </span>
        </div>
        {!portal && (
          <div className="headerTools">
            {!data.preview && <PortalLink socket={socket} online={online} />}
            <AppearanceControls />
            <ActivityButton
              items={historyItems}
              open={() => setPanel(ACTIVITY)}
            />
            <button
              className="icon"
              onClick={() => refresh(true)}
              disabled={!!pending}
              title={t("common.refresh")}
              aria-label={t("common.refresh")}
            >
              <RefreshCw />
            </button>
          </div>
        )}
      </header>
      {job?.id !== resumedId && bar(openJob)}
      {route.resource && !selected && (
        <main className="empty">
          {t("common.resourceNotFound")}
          <button onClick={() => visit(route.view)}>
            {t("common.goBack")}
          </button>
        </main>
      )}
      {!route.resource && route.view === View.Environments && (
        <Environments workspace={workspace} inspect={inspect} />
      )}
      {!portal && !route.resource && route.view === View.Admin && (
        <Admin
          resources={all}
          change={workspace.adminChange}
          socket={socket}
          online={online}
          preview={data.preview}
        />
      )}
      {!route.resource && route.view === View.Map && (
        <ResourceMap
          key={filterKey(data)}
          selection={selection}
          workspace={workspace}
          inspect={inspect}
        />
      )}
      {!route.resource && route.view === View.List && (
        <ResourceList
          workspace={workspace}
          selection={selection}
          inspect={inspect}
        />
      )}
      {selected && (
        <ResourceDetail
          key={selected.name}
          workspace={workspace}
          selected={selected}
          inspect={inspect}
          route={route}
          visit={visit}
          showTag={(kind, tag) => {
            const id = tag.split(":")[0];
            if (Object.hasOwn(data.tags?.groups || {}, id)) {
              selection.setCategory();
              selection.pick("group:" + id);
            } else selection.setCategory(kind, "", [tag]);
            visit(View.List);
          }}
        />
      )}
      {panel === ACTIVITY && (
        <Drawer
          wide
          title={t("common.activityHistory")}
          close={() => setPanel(null)}
        >
          {bar(openJob)}
          <ActivityList
            workspace={workspace}
            items={historyItems}
            logs={(name) => run(Op.Logs, [name])}
            canRead={(name) =>
              all.some((r) => r.name === name && can(r, Op.Logs))
            }
          />
        </Drawer>
      )}
      {panel === JOB && job && (
        <Drawer
          wide
          fill
          title={formatTitle(job.title)}
          close={() => setPanel(null)}
        >
          {bar()}
          <Timeline
            key={job.id}
            job={job}
            forceStop={
              job.action === Op.Stop &&
              job.names?.length &&
              job.profile === data.profile &&
              !workspace.disabled &&
              job.names.every((name) =>
                all.some(
                  (s) =>
                    s.name === name &&
                    s.control !== Control.Api &&
                    can(s, portal ? Op.ForceStop : Op.Stop),
                ),
              )
                ? workspace.forceStop
                : undefined
            }
            logs={(name) => run(Op.Logs, [name])}
            canRead={(name) =>
              all.some((r) => r.name === name && can(r, Op.Logs))
            }
          />
        </Drawer>
      )}
      {panel === OUTPUT && result && (
        <Drawer
          wide={result.action === Op.Logs}
          fill={result.action === Op.Logs}
          title={formatTitle(result.title)}
          close={() => setPanel(null)}
        >
          {bar(openJob)}
          <Output
            key={result.id}
            loadEarlier={workspace.loadEarlier}
            result={result}
            storageKey={portal?.scope}
            run={run}
            disabled={!online}
            inspect={inspect}
          />
        </Drawer>
      )}
    </>
  );
}
