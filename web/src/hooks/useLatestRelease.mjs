import { useEffect, useState } from "react";

export function useLatestRelease(api) {
  const [revision, bump] = useState(0);
  const [release, setRelease] = useState();
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    api("/about/latest", undefined, { signal })
      .catch(() => null)
      .then((result) => {
        if (!signal.aborted) setRelease(result ?? null);
      });
    return () => controller.abort();
  }, [api, revision]);
  function refresh() {
    setRelease(undefined);
    bump((value) => value + 1);
  }
  return { release, refresh };
}
