import React, { useEffect, useState } from "react";
import { Layers, LayoutGrid, Network, ShieldCheck } from "lucide-react";

import { SectionNavigation } from "#ui/SectionNavigation";

import { t } from "#i18n";

import { View } from "#model/appearance";

const pages = [
  [View.List, "common.resources", LayoutGrid],
  [View.Map, "common.map", Network],
  [View.Environments, "resources.environments", Layers],
  [View.Admin, "sharing.admin", ShieldCheck],
];

function readRoute(portal) {
  if (portal) return portal.readRoute();
  const params = new URLSearchParams(location.search);
  const view = params.get("view");
  return {
    view: pages.some(([id]) => id === view) ? view : View.List,
    resource: params.get("resource"),
  };
}

export function usePage(close, portal) {
  const [route, setRoute] = useState(() => readRoute(portal));
  useEffect(() => {
    function restore() {
      close(null);
      setRoute(readRoute(portal));
    }
    window.addEventListener("popstate", restore);
    return () => window.removeEventListener("popstate", restore);
  }, [close]);
  function visit(view, resource) {
    if (portal) {
      portal.visit(view, resource);
      return;
    }
    const url = new URL(location.href);
    url.searchParams.delete("view");
    url.searchParams.delete("resource");
    if (view !== View.List) url.searchParams.set("view", view);
    if (resource) url.searchParams.set("resource", resource);
    const state = {};
    if (resource && route.view === view) {
      // Related resources push detail entries too. Keep the overview reachable.
      if (!route.resource) state.detailDepth = 1;
      else if (history.state?.detailDepth)
        state.detailDepth = history.state.detailDepth + 1;
    }
    history.pushState(state, "", url);
    close(null);
    setRoute({ view, resource });
    window.scrollTo(0, 0);
  }
  return [route, visit];
}

export function PageMenu({ view, resource, visit, portal }) {
  const sections = portal ? pages.filter(([id]) => id !== View.Admin) : pages;
  return (
    <div className="pageMenu" role="group" aria-label={t("common.sections")}>
      <SectionNavigation
        sections={sections.map(([id, key, icon]) => ({
          id,
          label: t(key),
          icon,
        }))}
        current={view}
        placeholder={!!resource}
        onSelect={visit}
        label={t("common.sections")}
        pickerClassName="sectionPicker"
      />
    </div>
  );
}
