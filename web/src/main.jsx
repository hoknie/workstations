import React from "react";
import { createRoot } from "react-dom/client";

import { App } from "#app/App";

import { ThemeProvider } from "#ui/ThemeProvider";

const token = location.hash.slice(1) || sessionStorage.getItem("key");
if (location.hash) {
  if (token !== sessionStorage.getItem("key"))
    sessionStorage.removeItem("ws.activity");
  sessionStorage.setItem("key", token);
  history.replaceState(null, "", location.pathname + location.search);
}

createRoot(document.getElementById("root")).render(
  <ThemeProvider>
    <App token={token} />
  </ThemeProvider>,
);
