import React from "react";
import {
  Activity,
  Building2,
  ChevronRight,
  LayoutDashboard,
  PanelsTopLeft,
  Server,
  Settings,
  ShieldCheck,
  Star,
  Waypoints,
} from "lucide-react";

import { t } from "#i18n";

import { Tone } from "#model/appearance";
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
    route: { page, id },
    me,
    entries,
    organizations,
    prefs,
  } = ctx;
  const favorites = entries.filter((entry) =>
    prefs.favorites?.includes(entry.id),
  );
  const local = favorites.filter((entry) => !entry.organization_id);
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
  const link = (e) => (
    <button
      key={e.id}
      aria-current={
        page === PortalPage.Workspace && id === e.id ? "page" : undefined
      }
      title={e.name}
      onClick={() => {
        close();
        ctx.open(e.id);
      }}
    >
      <i
        className={
          e.offline
            ? Tone.Red
            : e.problems
              ? Tone.Orange
              : e.data
                ? Tone.Green
                : Tone.Gray
        }
      />
      <span>{e.name}</span>
      <Star />
    </button>
  );
  return (
    <div
      id="portal-nav"
      className="pt-nav"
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
      <div className="pt-tree">
        {local.length > 0 && (
          <small>{me.organization || t("common.personal")}</small>
        )}
        {local.map(link)}
        {organizations
          .filter((org) => favorites.some((e) => e.organization_id === org.id))
          .map((org) => (
            <details key={org.id} open>
              <summary>
                <Building2 />
                {org.name}
                <ChevronRight />
              </summary>
              <button
                onClick={() =>
                  go("/org/" + encodeURIComponent(org.id) + "/overview")
                }
              >
                {t("common.overview")}
              </button>
              {favorites.filter((e) => e.organization_id === org.id).map(link)}
            </details>
          ))}
      </div>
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
