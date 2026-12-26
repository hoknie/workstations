import { useLayoutEffect, useRef, useState } from "react";

export async function copyText(text) {
  await navigator.clipboard.writeText(text);
}

// Keep only feedback and the caller's row identifier, never the copied secret.
export function useClipboard(context, timeout) {
  const [result, setResult] = useState(null);
  const generation = useRef(0);
  function reset() {
    generation.current++;
    setResult(null);
  }
  useLayoutEffect(() => {
    reset();
    return () => {
      generation.current++;
    };
  }, [context]);
  useLayoutEffect(() => {
    if (!result || !timeout) return;
    const timer = setTimeout(reset, timeout);
    return () => clearTimeout(timer);
  }, [result, timeout]);
  async function copy(text, name) {
    const id = ++generation.current;
    setResult(null);
    let ok = true;
    try {
      await copyText(text);
    } catch {
      ok = false;
    }
    if (id === generation.current) setResult({ name, ok });
  }
  return { copy, result, reset };
}
