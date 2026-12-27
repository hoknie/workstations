import { useLayoutEffect } from "react";

import { useConfirmation } from "#hooks/useConfirmation";

import { t } from "#i18n";

export function useDraftGuard({ dirty, busy, route, close }) {
  const confirmation = useConfirmation(route.path, busy, 0, {
    cancelOnBack: false,
  });
  function allow() {
    if (busy) return false;
    return (
      !dirty ||
      confirmation.ask({
        title: t("common.discardPrompt"),
        label: t("common.discardChanges"),
      })
    );
  }
  useLayoutEffect(() => {
    if (!dirty && !busy) return;
    function unload(event) {
      event.preventDefault();
      event.returnValue = true;
    }
    window.addEventListener("beforeunload", unload);
    const guards = route.guards.current;
    guards.add(allow);
    return () => {
      guards.delete(allow);
      window.removeEventListener("beforeunload", unload);
    };
  });
  async function dismiss() {
    if (await allow()) close();
  }
  return { confirmation, dismiss, allow };
}
