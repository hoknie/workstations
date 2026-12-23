import React, { useEffect, useState } from "react";
import { Layers, LayoutGrid, Network, ShieldCheck } from "lucide-react";

import { Select } from "#ui/Select";

import { t } from "#i18n";

import "./PageMenu.css";

const pages = [
  ["list", "Resources", LayoutGrid],
  ["map", "Map", Network],
  ["environments", "Environments", Layers],
  ["admin", "Admin", ShieldCheck],
];

function readRoute() {
  const params = new URLSearchParams(location.search);
  const view = params.get("view");
  return {
    view: pages.some(([id]) => id === view) ? view : "list",
    resource: params.get("resource"),
  };
}

export function usePage(close) {
  const [route, setRoute] = useState(readRoute);
  useEffect(() => {
    function restore() {
      close(null);
      setRoute(readRoute());
    }
    window.addEventListener("popstate", restore);
    return () => window.removeEventListener("popstate", restore);
  }, [close]);
  function visit(view, resource) {
    const url = new URL("/", location.origin);
    if (view !== "list") url.searchParams.set("view", view);
    if (resource) url.searchParams.set("resource", resource);
    const state = { internal: true };
    if (
      resource &&
      route.view === view &&
      ["map", "environments"].includes(view)
    ) {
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

export function PageMenu({ view, resource, visit }) {
  const [, , CurrentIcon] = pages.find(([id]) => id === view);
  return (
    <div className="pageMenu" role="group" aria-label={t("Sections")}>
      <Select
        fieldClassName="sectionPicker"
        icon={CurrentIcon}
        aria-label={t("Sections")}
        value={resource ? "" : view}
        onChange={(event) => visit(event.target.value)}
      >
        {resource && (
          <option value="" disabled>
            {t("Sections")}
          </option>
        )}
        {pages.map(([id, label]) => (
          <option key={id} value={id}>
            {t(label)}
          </option>
        ))}
      </Select>
      {pages.map(([id, label, Icon]) => (
        <button
          key={id}
          onClick={() => visit(id)}
          aria-current={view === id ? "page" : undefined}
        >
          <Icon />
          {t(label)}
        </button>
      ))}
    </div>
  );
}
