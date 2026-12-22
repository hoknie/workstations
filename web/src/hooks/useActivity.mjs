import { useEffect, useState } from "react";

import {
  recordActivity,
  restoreActivity,
  serializeActivity,
} from "#model/activity";

export function useActivity(job) {
  const [items, setItems] = useState(() =>
    restoreActivity(sessionStorage.getItem("ws.activity")),
  );
  useEffect(() => {
    if (job?.complete) {
      const now = Date.now();
      setItems((old) => recordActivity(old, job, now));
    }
  }, [job]);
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
