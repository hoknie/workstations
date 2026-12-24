import { useLayoutEffect, useRef, useState } from "react";

export function useConfirmation(context, blocked) {
  const [question, setQuestion] = useState(null);
  const resolver = useRef(null);

  function ask(next) {
    if (blocked || resolver.current) return false;
    return new Promise((resolve) => {
      resolver.current = resolve;
      setQuestion(next);
    });
  }

  function answer(accepted) {
    const resolve = resolver.current;
    resolver.current = null;
    setQuestion(null);
    resolve?.(accepted);
  }

  // Navigation, disconnects and changes in another tab invalidate consent.
  useLayoutEffect(() => {
    setQuestion(null);
    const cancel = () => answer(false);
    window.addEventListener("popstate", cancel);
    return () => {
      window.removeEventListener("popstate", cancel);
      resolver.current?.(false);
      resolver.current = null;
    };
  }, [context, blocked]);

  return { ask, question, answer };
}
