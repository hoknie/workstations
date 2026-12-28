import React from "react";
import { ChevronRight } from "lucide-react";

import { t } from "#i18n";

import { View } from "#model/appearance";
import { pathFor, sectionTitle } from "#model/portal";
import { PortalPage, SettingsPage } from "#model/portalTypes";

import "./Breadcrumbs.css";

export function Breadcrumbs({ ctx, group }) {
  const { route, current, me, organizations } = ctx;
  const org =
    route.page === PortalPage.Organization
      ? route.id
      : current?.organization_id;
  const trail = [
    [
      current?.organization ||
        organizations.find((o) => o.id === org)?.name ||
        me.organization ||
        t("common.personal"),
      org ? "/org/" + encodeURIComponent(org) + "/overview" : "/",
    ],
  ];
  if (current) {
    trail.push([current.name, pathFor(current.id)]);
    const view = route.view || PortalPage.Resources;
    const title =
      view === View.Map
        ? t("common.map")
        : view === View.Environments
          ? t("resources.environments")
          : view === PortalPage.Activity
            ? t("portal.activity")
            : t("common.resources");
    trail.push([title, pathFor(current.id, view)]);
    if (route.resource)
      trail.push([
        current.services.find((s) => s.name === route.resource)?.title ||
          route.resource,
      ]);
  } else if (
    [PortalPage.Settings, PortalPage.Administration].includes(group) &&
    Object.values(SettingsPage).includes(route.id)
  ) {
    trail.push([sectionTitle(group), "/" + group], [sectionTitle(route.id)]);
  } else {
    trail.push([sectionTitle(group)]);
  }
  return (
    <div
      className="pt-path"
      role="navigation"
      aria-label={t("portal.breadcrumbs")}
    >
      {trail.map(([label, href], index) =>
        index === trail.length - 1 ? (
          <strong key={index} title={label} aria-current="page">
            {label}
          </strong>
        ) : (
          <React.Fragment key={index}>
            <a
              href={href}
              title={label}
              onClick={(event) => {
                if (
                  event.ctrlKey ||
                  event.metaKey ||
                  event.shiftKey ||
                  event.altKey
                )
                  return;
                event.preventDefault();
                route.go(href);
              }}
            >
              {label}
            </a>
            <ChevronRight aria-hidden="true" />
          </React.Fragment>
        ),
      )}
    </div>
  );
}
