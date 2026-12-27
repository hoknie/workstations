import { useEffect, useRef, useState } from "react";

import { pendingLogs, useLogStream } from "#hooks/useLogStream";

import { portalLogs } from "#api/portalLogs";

export function usePortalLogs({ api, workspace, name, profile, interval }) {
  const socket = useRef(null);
  const current = useRef(profile);
  const initial = () => pendingLogs([name], name);
  const [result, setResult] = useState(initial);
  useEffect(() => {
    const client = portalLogs({
      api,
      workspace,
      interval,
      send: ({ id, data, error }) => showLogs(id, data, error),
    });
    socket.current = client;
    return client.close;
  }, []);
  const { showLogs, loadEarlier } = useLogStream({
    open: true,
    result,
    setResult,
    socket,
    online: true,
    profile: current,
  });
  return { result, loadEarlier, refresh: () => setResult(initial()) };
}
