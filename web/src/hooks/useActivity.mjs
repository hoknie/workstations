import { useEffect, useMemo, useState } from "react";

import { activityItems, recordActivity } from "#model/activity";

export function useActivity({ job, recovered, activity, data }) {
  // Keep live results for immediate viewing. The server owns membership and order.
  const [live, setLive] = useState([]);
  const completed = job?.complete ? job : recovered;
  useEffect(() => {
    if (!completed) return;
    const now = Date.now();
    setLive((old) => recordActivity(old, completed, now));
  }, [completed]);
  return useMemo(() => {
    return activityItems(activity, live, data);
  }, [activity, live, data]);
}
