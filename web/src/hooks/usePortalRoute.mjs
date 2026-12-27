import { useEffect, useRef, useState } from "react";

import { routeParts } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

export function usePortalRoute() {
  const [path, change] = useState(location.pathname);
  const guards = useRef(new Set());
  const position = useRef(history.state?.portalPosition ?? 0);
  const navigating = useRef(false);

  async function navigate(commit, cancel) {
    if (navigating.current) {
      cancel?.();
      return;
    }
    navigating.current = true;
    try {
      for (const allow of [...guards.current].reverse()) {
        if (!(await allow())) {
          cancel?.();
          return;
        }
      }
      commit();
    } finally {
      navigating.current = false;
    }
  }
  useEffect(() => {
    history.replaceState(
      { ...history.state, portalPosition: position.current },
      "",
    );
    const listen = () => {
      const next = location.pathname;
      const target = history.state?.portalPosition;
      if (target === position.current && (navigating.current || next === path))
        return;
      navigate(
        () => {
          position.current = target ?? position.current;
          change(next);
        },
        () => {
          if (target != null && target !== position.current)
            history.go(position.current - target);
          else
            history.replaceState(
              { portalPosition: position.current },
              "",
              path,
            );
        },
      );
    };
    window.addEventListener("popstate", listen);
    return () => window.removeEventListener("popstate", listen);
  }, [path]);
  function go(next) {
    if (!next.startsWith("/") || next.startsWith("//")) return;
    const url = new URL(next, location.href);
    if (
      url.origin !== location.origin ||
      (url.pathname === location.pathname && url.search === location.search)
    )
      return;
    navigate(() => {
      history.pushState(
        { portalPosition: ++position.current },
        "",
        url.pathname + url.search,
      );
      change(url.pathname);
      // The embedded workspace also subscribes to route changes.
      window.dispatchEvent(
        new PopStateEvent("popstate", { state: history.state }),
      );
      window.scrollTo(0, 0);
    });
  }
  const [page, id, view, resource] = routeParts(path);
  return {
    guards,
    path,
    go,
    page: page || PortalPage.Overview,
    id,
    view,
    resource,
  };
}
