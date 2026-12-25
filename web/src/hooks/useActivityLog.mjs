import { useEffect, useMemo, useState } from "react";

import { useNamedJob } from "#hooks/useNamedJob";

export function useActivityLog(item, workspace) {
  const [reply, setReply] = useState(null);
  const id = item?.restored ? item.id : null;
  const { online, socket, data } = workspace ?? {};
  useEffect(() => {
    if (!id || !online) return;
    let current = true;
    socket.current
      .request({ action: "activity", operation: id })
      .then((events) => {
        if (current) setReply({ id, events });
      })
      .catch(() => {
        if (current) setReply({ id, events: null });
      });
    return () => {
      current = false;
    };
  }, [id, online, socket]);
  const restored = useMemo(
    () =>
      id && reply?.id === id && Array.isArray(reply.events)
        ? { ...item, events: reply.events, restored: false }
        : null,
    [id, item, reply],
  );
  return {
    job: useNamedJob(restored, data) ?? item,
    loading: id && online && reply?.id !== id,
  };
}
