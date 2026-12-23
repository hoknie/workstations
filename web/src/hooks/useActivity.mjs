import { useEffect, useState } from "react";

import {
  recordActivity,
  restoreActivity,
  serializeActivity,
} from "#model/activity";

export function useActivity(job, recovered) {
  const [items, setItems] = useState(() =>
    restoreActivity(sessionStorage.getItem("ws.activity")),
  );
  const completed = job?.complete ? job : recovered;
  useEffect(() => {
    if (!completed) return;
    const now = Date.now();
    setItems((old) => recordActivity(old, completed, now));
  }, [completed]);
  useEffect(() => {
    try {
      sessionStorage.setItem("ws.activity", serializeActivity(items));
    } catch {
      // Storage quotas must not break the live dashboard.
      sessionStorage.removeItem("ws.activity");
    }
  }, [items]);
  return items;
}
