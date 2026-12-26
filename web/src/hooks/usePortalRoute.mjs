import { useEffect, useState } from "react";

import { routeParts } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

export function usePortalRoute() {
  const [path, change] = useState(location.pathname);
  useEffect(() => {
    const listen = () => change(location.pathname);
    window.addEventListener("popstate", listen);
    return () => window.removeEventListener("popstate", listen);
  }, []);
  function go(path) {
    if (!path.startsWith("/") || path.startsWith("//")) return;
    const url = new URL(path, location.href);
    if (url.origin !== location.origin) return;
    history.pushState(null, "", url.pathname + url.search);
    window.dispatchEvent(new PopStateEvent("popstate"));
    window.scrollTo(0, 0);
  }
  const [page, id, view, resource] = routeParts(path);
  return { path, go, page: page || PortalPage.Overview, id, view, resource };
}
