import React from "react";
import { createRoot } from "react-dom/client";

import { App } from "#app/App";
import { BrowserLogin } from "#app/BrowserLogin";

import { ThemeProvider } from "#ui/ThemeProvider";

import { BrowserEvent, LocalApp } from "#model/localApp";

import { browserSession } from "#api/browser";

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
const fragment = location.hash.slice(1);
const code = new URLSearchParams(fragment).get("pair");
if (fragment)
  history.replaceState(null, "", location.pathname + location.search);
sessionStorage.removeItem("ws.activity");
if (local || code) sessionStorage.removeItem("key");
else if (fragment) sessionStorage.setItem("key", fragment);
const root = createRoot(document.getElementById("root"));
function render(token, initialCode) {
  root.render(
    <ThemeProvider>
      {token ? (
        <App token={token} />
      ) : (
        <BrowserLogin
          app={LocalApp.Dashboard}
          initialCode={initialCode}
          onLogin={connected}
        />
      )}
    </ThemeProvider>,
  );
}
function connected(token) {
  let first = true;
  render(() => {
    if (first) {
      first = false;
      return token;
    }
    return browserSession(LocalApp.Dashboard);
  });
}
window.addEventListener(BrowserEvent.LoginRequired, () => {
  sessionStorage.removeItem("key");
  render(null);
});
render(local ? localSession : sessionStorage.getItem("key"), code);
