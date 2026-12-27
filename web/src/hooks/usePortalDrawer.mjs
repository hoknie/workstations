import { useEffect, useRef, useState } from "react";

import { DrawerKind } from "#model/portalTypes";

export function usePortalDrawer(path) {
  const [drawer, setDrawer] = useState(null);
  const serial = useRef(0);
  function show(next) {
    setDrawer({ ...next, instance: ++serial.current });
  }
  // A completion may arrive after another drawer of the same kind has opened.
  function close() {
    setDrawer((current) => (current === drawer ? null : current));
  }
  useEffect(() => setDrawer(null), [path]);
  useEffect(() => {
    function keydown(e) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (!document.querySelector("dialog[open]"))
          show({ type: DrawerKind.Palette });
      }
    }
    window.addEventListener("keydown", keydown);
    return () => window.removeEventListener("keydown", keydown);
  }, []);
  return { drawer, show, close };
}
