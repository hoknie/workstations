import { useEffect, useState } from "react";

import { SidebarMode } from "#model/appearance";

export function usePortalSidebar(prefs, preferences, path) {
  const [mobile, setMobile] = useState(false);
  useEffect(() => setMobile(false), [path]);
  useEffect(() => {
    const escape = (e) => {
      if (e.key === "Escape") setMobile(false);
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, []);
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
  const expanded = narrow ? mobile : side === SidebarMode.Expanded;
  const sidebar = () =>
    narrow
      ? setMobile(!mobile)
      : preferences({
          sidebar: expanded ? SidebarMode.Compact : SidebarMode.Expanded,
        });
  return { mobile, setMobile, side, narrow, expanded, sidebar };
}
