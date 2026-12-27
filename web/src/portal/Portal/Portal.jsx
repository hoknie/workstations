import React, { useEffect, useRef, useState } from "react";
import {
  Bell,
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
import { usePortalRoute } from "#hooks/usePortalRoute";

import { t } from "#i18n";

import { SidebarMode } from "#model/appearance";
import {
  pathFor,
  portalKey,
  readSaved,
  save,
  sectionTitle,
} from "#model/portal";
import { DrawerKind, PortalPage, Risk } from "#model/portalTypes";

import "./Portal.css";

const shortcut = navigator.platform.includes("Mac") ? "⌘ K" : "Ctrl K";
export function Portal({ api, me, token, logout, reauthenticate }) {
  const route = usePortalRoute();
  const portal = usePortal(api, me, token, route);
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
  const [drawer, show] = useState(null);
  const [flash, status] = useState("");
  const [mobile, setMobile] = useState(false);
  const previous = useRef();
  const unread = notifications.filter(
    (n) => !n.read && !prefs.muted?.includes(n.workspace),
  ).length;
  useEffect(() => {
    document.title =
      (current?.name || sectionTitle(page)) +
      " - " +
      t("portal.workstationPortal");
    show(null);
    setMobile(false);
    status("");
    if (page !== PortalPage.Workspace) return;
    const key = portalKey(me, ["page", route.id]);
    return () =>
      save(key, { path, scroll: previous.current || 0 }, "sessionStorage");
  }, [path]);
  useEffect(() => {
    if (!flash) return;
    const t = setTimeout(() => status(""), 5000);
    return () => clearTimeout(t);
  }, [flash]);
  useEffect(() => {
    const keydown = (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (!document.querySelector("dialog[open]"))
          show({ type: DrawerKind.Palette });
      }
      if (e.key === "Escape") setMobile(false);
    };
    const scroll = () => {
      previous.current = window.scrollY;
    };
    window.addEventListener("keydown", keydown);
    window.addEventListener("scroll", scroll);
    return () => {
      window.removeEventListener("keydown", keydown);
      window.removeEventListener("scroll", scroll);
    };
  }, []);
  function open(id) {
    const saved = readSaved(
      portalKey(me, ["page", id]),
      null,
      "sessionStorage",
    );
    go(
      !prefs.resetView &&
        saved?.path.startsWith("/w/" + encodeURIComponent(id) + "/")
        ? saved.path
        : pathFor(id),
    );
    show(null);
    setMobile(false);
  }
  const favorite = (id) =>
    preferences({
      favorites: prefs.favorites?.includes(id)
        ? prefs.favorites.filter((k) => k !== id)
        : [...(prefs.favorites || []), id],
    });
  const side =
    prefs.sidebar === SidebarMode.Expanded || !prefs.sidebar
      ? SidebarMode.Expanded
      : SidebarMode.Compact;
  const [narrow, resize] = useState(
    () => matchMedia("(max-width: 900px)").matches,
  );
  useEffect(() => {
    const media = matchMedia("(max-width: 900px)");
    const change = () => {
      resize(media.matches);
      setMobile(false);
    };
    media.addEventListener("change", change);
    return () => media.removeEventListener("change", change);
  }, []);
  const ctx = {
    ...portal,
    show,
    logout,
    reauthenticate,
    open,
    favorite,
    status,
  };
  const expanded = narrow ? mobile : side === SidebarMode.Expanded;
  const sidebar = () =>
    narrow
      ? setMobile(!mobile)
      : preferences({
          sidebar: expanded ? SidebarMode.Compact : SidebarMode.Expanded,
        });
  const group = page === PortalPage.Organization ? route.view : page;
  const title = current?.name || sectionTitle(group);
  if (portal.offline)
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
              title={t("portal.notifications")}
              aria-label={t("portal.notifications")}
              onClick={() => show({ type: DrawerKind.Notifications })}
            >
              <Bell />
              {unread > 0 && <i />}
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
      {drawer && <PortalDrawers key={drawer.type} drawer={drawer} ctx={ctx} />}
    </div>
  );
}
