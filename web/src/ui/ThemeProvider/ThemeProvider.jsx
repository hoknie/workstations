import React, {
  createContext,
  useEffect,
  useLayoutEffect,
  useState,
} from "react";

const storageKey = "ws.theme";
export const ThemeContext = createContext({ theme: "system" });

function normalize(value) {
  return value === "dark" || value === "light" ? value : "system";
}

function savedTheme() {
  try {
    return normalize(window.localStorage.getItem(storageKey));
  } catch {
    return "system";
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
