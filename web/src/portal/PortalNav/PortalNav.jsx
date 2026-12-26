import React from "react";
import {
  Activity,
  LayoutDashboard,
  PanelsTopLeft,
  Server,
  Settings,
  ShieldCheck,
  Star,
  Waypoints,
} from "lucide-react";

import { t } from "#i18n";

import { sectionTitle } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

const pages = [
  [PortalPage.Overview, LayoutDashboard],
  [PortalPage.Favorites, Star],
  [PortalPage.Workspaces, PanelsTopLeft],
  [PortalPage.Servers, Server],
  [PortalPage.Activity, Activity],
];
export function PortalNav({ ctx, close }) {
  const {
    route: { page },
    me,
  } = ctx;
  function go(path) {
    close();
    ctx.route.go(path);
  }
  const item = ([section, Icon]) => (
    <button
      key={section}
      title={sectionTitle(section)}
      aria-current={section === page ? "page" : undefined}
      onClick={() => go(section === PortalPage.Overview ? "/" : "/" + section)}
    >
      <Icon />
      <span>{sectionTitle(section)}</span>
    </button>
  );
  return (
    <div
      id="portal-nav"
      className="pt-nav uiNav"
      role="navigation"
      aria-label={t("portal.portalNavigation")}
    >
      <button
        className="brand"
        aria-label={t("portal.workstationPortal")}
        onClick={() => go("/")}
      >
        <b>
          <Waypoints />
        </b>
        <span>Workstation</span>
      </button>
      <div>{pages.map(item)}</div>
      <div>
        {item([PortalPage.Settings, Settings])}
        {(me.admin || me.audit) &&
          item([PortalPage.Administration, ShieldCheck])}
        <button
          className="pt-account"
          onClick={() => go("/settings/profile")}
          title={me.name}
        >
          <b>{(me.name || me.id)?.slice(0, 1).toUpperCase()}</b>
          <span>{me.name || me.id}</span>
        </button>
      </div>
    </div>
  );
}
