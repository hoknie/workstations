import { useLayoutEffect, useState } from "react";

// Invalidate the stored intent as soon as the context stops matching.
export function useValidChoice(matches) {
  const [choice, setChoice] = useState(null);
  const valid = choice && matches(choice);
  useLayoutEffect(() => {
    if (choice && !valid) setChoice(null);
  }, [choice, valid]);
  return [valid ? choice : null, setChoice];
}
