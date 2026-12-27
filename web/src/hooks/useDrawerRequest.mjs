import { useLayoutEffect, useRef, useState } from "react";

export function useDrawerRequest({ refresh, close }) {
  const [message, fail] = useState("");
  const [busy, wait] = useState(false);
  const mounted = useRef(false);
  useLayoutEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  async function send(request, success = close) {
    if (busy) return;
    fail("");
    wait(true);
    try {
      await request();
      refresh?.();
      if (mounted.current) success?.();
    } catch (error) {
      if (mounted.current) fail(error.message);
    } finally {
      if (mounted.current) wait(false);
    }
  }
  return { message, busy, send };
}
