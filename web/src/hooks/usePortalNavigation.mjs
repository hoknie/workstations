import { useEffect, useRef } from "react";

import { pathFor, portalKey, readSaved, save } from "#model/portal";
import { PortalPage } from "#model/portalTypes";

export function usePortalNavigation({ route, me, prefs, preferences }) {
  const { page, path, go } = route;
  const previous = useRef();
  useEffect(() => {
    if (page !== PortalPage.Workspace) return;
    const key = portalKey(me, ["page", route.id]);
    return () =>
      save(key, { path, scroll: previous.current || 0 }, "sessionStorage");
  }, [path]);

  useEffect(() => {
    const scroll = () => {
      previous.current = window.scrollY;
    };
    window.addEventListener("scroll", scroll);
    return () => window.removeEventListener("scroll", scroll);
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
  }
  const favorite = (id) =>
    preferences({
      favorites: prefs.favorites?.includes(id)
        ? prefs.favorites.filter((k) => k !== id)
        : [...(prefs.favorites || []), id],
    });

  return { open, favorite };
}
