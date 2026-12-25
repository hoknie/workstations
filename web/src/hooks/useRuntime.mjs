import { useEffect, useState } from "react";

export function useRuntime(workspace, name) {
  const { socket, online, data, activeJob } = workspace;
  const [result, setResult] = useState(null);
  const [revision, refresh] = useState(0);
  const profile = data.profile;
  useEffect(() => {
    if (!online || activeJob) return;
    let current = true;
    socket.current
      .request({ action: "runtime", names: [name], profile })
      .then((info) => {
        if (current) setResult({ info });
      })
      .catch((error) => {
        if (current) setResult({ error: error.cause ?? error.message });
      });
    return () => {
      current = false;
    };
  }, [online, activeJob, profile, name, socket, revision]);
  return {
    result,
    reload: () => {
      setResult(null);
      refresh((n) => n + 1);
    },
  };
}
