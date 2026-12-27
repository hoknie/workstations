import React, { useEffect, useState, useSyncExternalStore } from "react";
import { KeyRound, Waypoints } from "lucide-react";

import { AppearanceControls } from "#ui/AppearanceControls";

import { locale, subscribeLanguage, t } from "#i18n";

import { LocalApp, pairCommand } from "#model/localApp";

import { browserSession } from "#api/browser";

import "./BrowserLogin.css";

const language = () => locale;
export function BrowserLogin({
  app,
  initialCode,
  onLogin,
  renderOffline,
  onDenied,
}) {
  const lang = useSyncExternalStore(subscribeLanguage, language, language);
  const [busy, setBusy] = useState(true);
  const [unavailable, setUnavailable] = useState(false);
  const [failed, setFailed] = useState(false);
  const [code, setCode] = useState("");
  async function login(value) {
    setBusy(true);
    setFailed(false);
    try {
      const token = await browserSession(app, value || undefined);
      setUnavailable(false);
      if (token) onLogin(token);
    } catch (error) {
      setUnavailable(!value && !!error.unavailable);
      if (!value && error.unavailable === false) onDenied?.();
      setFailed(!!value);
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    login(initialCode);
    // A second launch can reuse a tab already showing the pairing form.
    function receiveCode() {
      const next = new URLSearchParams(location.hash.slice(1)).get("pair");
      if (!next) return;
      history.replaceState(null, "", location.pathname + location.search);
      login(next);
    }
    window.addEventListener("hashchange", receiveCode);
    return () => window.removeEventListener("hashchange", receiveCode);
  }, []);
  useEffect(() => {
    if (!unavailable || !renderOffline || busy) return;
    const timer = setTimeout(() => login(), 15000);
    return () => clearTimeout(timer);
  }, [unavailable, busy, renderOffline]);
  if (unavailable && renderOffline)
    return renderOffline(() => {
      if (!busy) login();
    });
  if (busy)
    return (
      <main className="uiLogin browserLogin" role="status">
        {t("portal.connecting")}
      </main>
    );
  return (
    <main className="uiLogin browserLogin" lang={lang}>
      <form
        className="uiLoginPanel"
        onSubmit={(event) => {
          event.preventDefault();
          login(code.replace(/[\s-]/g, "").toUpperCase());
        }}
      >
        <div className="brand">
          <Waypoints />
          Workstation
        </div>
        <h1>
          {app === LocalApp.Portal
            ? t("portal.personalPortal")
            : t("common.trustBrowser")}
        </h1>
        <p>{t("portal.signInHint")}</p>
        <code>{pairCommand(app)}</code>
        <label>
          {t("common.pairingCode")}
          <input
            className="textField"
            placeholder="•••• •••• ••••"
            aria-invalid={failed}
            autoFocus
            required
            autoComplete="one-time-code"
            autoCapitalize="characters"
            spellCheck={false}
            value={code}
            onChange={(e) => {
              setFailed(false);
              setCode(e.target.value);
            }}
          />
        </label>
        {failed && <p role="alert">{t("common.pairingFailed")}</p>}
        <button className="primary" disabled={!code.trim()}>
          <KeyRound />
          {t("common.trustBrowser")}
        </button>
        <div className="controls">
          <AppearanceControls />
        </div>
      </form>
    </main>
  );
}
