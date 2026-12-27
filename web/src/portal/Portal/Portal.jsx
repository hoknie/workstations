import React, { useEffect, useState } from "react";
import {
  Bell,
  BellRing,
  History,
  PanelLeft,
  PanelLeftClose,
  RefreshCw,
  Search,
} from "lucide-react";

import { Activity } from "#portal/Activity";
import { Directory } from "#portal/Directory";
import { OfflinePortal } from "#portal/OfflinePortal";
import { Overview } from "#portal/Overview";
import { PortalDrawers } from "#portal/PortalDrawers";
import { PortalNav } from "#portal/PortalNav";
import { PortalSettings } from "#portal/PortalSettings";
import { Workspace } from "#portal/Workspace";

import { AppearanceControls } from "#ui/AppearanceControls";

import { usePortal } from "#hooks/usePortal";
import { usePortalDrawer } from "#hooks/usePortalDrawer";
import { usePortalNavigation } from "#hooks/usePortalNavigation";
import { usePortalRoute } from "#hooks/usePortalRoute";
import { usePortalSidebar } from "#hooks/usePortalSidebar";

import { t } from "#i18n";

import { SidebarMode } from "#model/appearance";
import { operationNotices } from "#model/operationNotices";
import { pathFor, sectionTitle } from "#model/portal";
import { DrawerKind, PortalPage, Risk } from "#model/portalTypes";

import "./Portal.css";

const shortcut = navigator.platform.includes("Mac") ? "⌘ K" : "Ctrl K";
export function Portal({ api, me, token, logout, reauthenticate }) {
  const route = usePortalRoute();
  const { drawer, show, close } = usePortalDrawer(route.path);
  const portal = usePortal(
    api,
    me,
    token,
    route,
    drawer?.type === DrawerKind.Notifications,
  );
  const {
    notifications,
    refresh,
    ready,
    busy,
    current,
    prefs,
    preferences,
    error,
    entries,
  } = portal;
  const { go, path, page } = route;
  const { mobile, setMobile, side, narrow, expanded, sidebar } =
    usePortalSidebar(prefs, preferences, path);
  const { open, favorite } = usePortalNavigation(portal);
  const [flash, status] = useState("");
  const [failures, setFailures] = useState([]);
  function reportFailure(failure) {
    setFailures((old) => [failure, ...old].slice(0, 20));
  }
  const unread = Object.entries(portal.notificationPage.unread).reduce(
    (sum, [workspace, count]) =>
      sum + (prefs.muted?.includes(workspace) ? 0 : count),
    failures.filter((item) => !item.read).length,
  );
  useEffect(() => {
    document.title =
      (current?.name || sectionTitle(page)) +
      " - " +
      t("portal.workstationPortal");
  }, [current?.name, page]);
  useEffect(() => status(""), [path]);
  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => status(""), 5000);
    return () => clearTimeout(t);
  }, [flash]);
  const notices = operationNotices(portal.operations, notifications, me.id);
  const ctx = {
    notices,
    reportFailure,
    failures,
    clearFailures: () =>
      setFailures((old) => old.filter((item) => !failures.includes(item))),
    readFailures: () =>
      setFailures((old) =>
        old.map((item) =>
          failures.includes(item) ? { ...item, read: true } : item,
        ),
      ),
    dismissFailure: (id) =>
      setFailures((old) => old.filter((item) => item.id !== id)),
    ...portal,
    show,
    logout,
    reauthenticate,
    open,
    favorite,
    status,
  };
  const group = page === PortalPage.Organization ? route.view : page;
  const title = current?.name || sectionTitle(group);
  if (portal.offline && !route.guards.current.size)
    return <OfflinePortal retry={refresh} unsaved={portal.unsaved} />;
  return (
    <div
      className={
        "pt-shell pt-" +
        (narrow ? SidebarMode.Expanded : side) +
        (mobile ? " pt-mobile" : "")
      }
    >
      {mobile && (
        <button
          className="pt-mask"
          aria-label={t("common.close")}
          onClick={() => setMobile(false)}
        />
      )}
      <PortalNav ctx={ctx} close={() => setMobile(false)} />
      <div className="pt-body" inert={mobile || undefined}>
        <div className="uiHeader pt-top">
          <button
            className="icon"
            title={t("portal.toggleSidebar")}
            aria-label={t("portal.toggleSidebar")}
            aria-controls="portal-nav"
            aria-expanded={expanded}
            onClick={sidebar}
          >
            {expanded ? <PanelLeftClose /> : <PanelLeft />}
          </button>
          <span className="pt-crumb">
            {current?.organization || me.organization || t("common.personal")}
          </span>
          <span className="pt-crumb">/</span>
          <strong>{title}</strong>
          {current?.criticality === Risk.High && (
            <span className="phase red">
              {current.environment || t("portal.highRisk")}
            </span>
          )}
          <div className="pt-tools">
            {page === PortalPage.Workspace &&
              current &&
              route.view !== PortalPage.Activity && (
                <button
                  className="icon"
                  title={t("portal.workspaceActivity")}
                  aria-label={t("portal.workspaceActivity")}
                  onClick={() => go(pathFor(current.id, PortalPage.Activity))}
                >
                  <History />
                </button>
              )}
            <button
              className="pt-search"
              title={t("common.search")}
              aria-label={t("common.search")}
              onClick={() => show({ type: DrawerKind.Palette })}
            >
              <Search />
              <span>{t("common.search")}</span>
              <kbd>{shortcut}</kbd>
            </button>
            <button
              className="icon"
              title={t("common.refresh")}
              aria-label={t("common.refresh")}
              disabled={busy}
              onClick={refresh}
            >
              <RefreshCw />
            </button>
            <button
              className="icon pt-bell"
              title={
                notices.active.length
                  ? t("operations.operationProgress") +
                    " · " +
                    notices.active.length
                  : t("portal.notifications")
              }
              aria-label={
                unread
                  ? t("portal.unreadCount", { count: unread })
                  : t("portal.notifications")
              }
              onClick={() => show({ type: DrawerKind.Notifications })}
            >
              {notices.active.length ? (
                <BellRing className="pt-bell-active" />
              ) : (
                <Bell />
              )}
              {unread > 0 && (
                <span className="pt-unread">
                  {unread > 99 ? "99+" : unread}
                </span>
              )}
            </button>
            <AppearanceControls />
          </div>
        </div>
        {portal.unsaved && (
          <p role="status">{t("portal.preferencesUnsaved")}</p>
        )}
        {error && (
          <p role="alert">
            {error}
            <button onClick={refresh}>{t("common.retry")}</button>
          </p>
        )}
        {flash && (
          <div className="pt-toast" role="status">
            {flash}
          </div>
        )}
        {!ready ? (
          <main className="loading">{error || t("common.loading")}</main>
        ) : page === PortalPage.Workspace ? (
          current ? (
            <Workspace
              key={JSON.stringify([
                current.id,
                current.organization_user,
                current.name,
                current.criticality,
              ])}
              ctx={ctx}
            />
          ) : (
            <main className="empty">
              {t("portal.workspaceUnavailable")}
              <button onClick={() => go("/workspaces")}>
                {t("common.workspaces")}
              </button>
            </main>
          )
        ) : group === PortalPage.Overview ? (
          <Overview
            ctx={ctx}
            entries={
              page === PortalPage.Organization
                ? entries.filter((e) => e.organization_id === route.id)
                : entries
            }
          />
        ) : [
            PortalPage.Workspaces,
            PortalPage.Favorites,
            PortalPage.Servers,
          ].includes(page) ? (
          <Directory key={page} ctx={ctx} />
        ) : page === PortalPage.Activity ? (
          <Activity ctx={ctx} />
        ) : [
            PortalPage.Settings,
            PortalPage.Administration,
            PortalPage.Organization,
          ].includes(page) ? (
          <PortalSettings key={path} ctx={ctx} />
        ) : (
          <main className="empty">
            <button onClick={() => go("/")}>{t("common.overview")}</button>
          </main>
        )}
      </div>
      {drawer && (
        <PortalDrawers
          key={drawer.instance}
          close={close}
          drawer={drawer}
          ctx={ctx}
        />
      )}
    </div>
  );
}
