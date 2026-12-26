import React from "react";
import { createRoot } from "react-dom/client";

import { App } from "#app/App";

import { ThemeProvider } from "#ui/ThemeProvider";

async function localSession() {
  const response = await fetch("/session", {
    method: "POST",
    mode: "same-origin",
    // WebKit otherwise sends Origin: null on POST under the page's no-referrer policy.
    referrerPolicy: "same-origin",
    redirect: "error",
  });
  return response.ok ? response.text() : "";
}

const local = document.documentElement.hasAttribute("data-local-session");
const token = local
  ? localSession
  : location.hash.slice(1) || sessionStorage.getItem("key");
sessionStorage.removeItem("ws.activity");
if (local) sessionStorage.removeItem("key");
else if (location.hash) sessionStorage.setItem("key", token);
if (location.hash) {
  if (token !== sessionStorage.getItem("key"))
    sessionStorage.removeItem("ws.activity");
  sessionStorage.setItem("key", token);
}
if (location.hash) {
  history.replaceState(null, "", location.pathname + location.search);
}

createRoot(document.getElementById("root")).render(
  <ThemeProvider>
    <App token={token} />
  </ThemeProvider>,
);
