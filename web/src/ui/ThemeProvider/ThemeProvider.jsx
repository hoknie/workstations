import React, {
  createContext,
  useEffect,
  useLayoutEffect,
  useState,
} from "react";

import { Theme } from "#model/appearance";

const storageKey = "ws.theme";
export const ThemeContext = createContext({ theme: Theme.System });

function normalize(value) {
  return value === Theme.Dark || value === Theme.Light ? value : Theme.System;
}

function savedTheme() {
  try {
    return normalize(window.localStorage.getItem(storageKey));
  } catch {
    return Theme.System;
  }
}

export function ThemeProvider({ children }) {
  const [theme, setTheme] = useState(savedTheme);
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    function onStorage(event) {
      if (event.key === storageKey || event.key === null)
        setTheme(savedTheme());
    }
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);
  function chooseTheme(value) {
    const next = normalize(value);
    setTheme(next);
    try {
      window.localStorage.setItem(storageKey, next);
    } catch {
      // Keep the selection in this tab when browser storage is unavailable.
    }
  }
  return (
    <ThemeContext.Provider value={{ theme, chooseTheme }}>
      {children}
    </ThemeContext.Provider>
  );
}
