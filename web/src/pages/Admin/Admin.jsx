import React from "react";
import {
  Check,
  Copy,
  KeyRound,
  Radio,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";

import { useAdmin } from "#hooks/useAdmin";

import { serverMessage, t } from "#i18n";

import "./Admin.css";

export function Admin({ socket, online, preview }) {
  const {
    state,
    error,
    setError,
    secret,
    setSecret,
    copied,
    setCopied,
    send,
    locked,
    ready,
  } = useAdmin(socket, online, preview);
  return (
    <main className="pageSheet">
      <h1>{t("Admin")}</h1>
      <p>{t("Access to resource status from other workstations")}</p>
      {preview ? (
        <div className="tip">
          <ShieldCheck />
          {t("Access management is disabled in the example.")}
        </div>
      ) : (
        <>
          {(!online || error) && (
            <p role="alert">
              {serverMessage(error) || t("Dashboard disconnected")}
            </p>
          )}
          <div className="pageGrid">
            <section>
              <h2>
                <Radio />
                {t("Server mode")}
              </h2>
              <p>
                {t(
                  "The API provides read access to local resource status and endpoints.",
                )}{" "}
                {t("Controls and logs stay in the dashboard.")}
              </p>
              <button
                role="switch"
                aria-label={t("Server mode")}
                aria-checked={!!state?.enabled}
                disabled={locked}
                onClick={() => send(state.enabled ? "disable" : "enable")}
              >
                <span className="switchTrack" />
                {!state
                  ? t("Loading...")
                  : state.enabled
                    ? t("Enabled")
                    : t("Disabled")}
              </button>
              {state?.overridden && (
                <button
                  className="link"
                  disabled={locked}
                  onClick={() => send("reset")}
                >
                  {t("Restore YAML setting")}
                </button>
              )}
              <div className="apiPath">
                <strong>GET</strong>{" "}
                {state?.url || location.origin + "/api/v1/snapshot"}
              </div>
              <small>
                {state?.listen_error
                  ? t("Startup failed")
                  : ready
                    ? t("Bearer token access")
                    : state?.enabled
                      ? t("Create a token to allow access")
                      : t("Access blocked")}{" "}
                -{" "}
                {state?.host
                  ? t("Interface {host} - port {port}", state)
                  : t("Localhost only")}
              </small>
            </section>
            <section>
              <h2>
                <KeyRound />
                {t("Access token")}
              </h2>
              <p>
                {state?.external
                  ? t(
                      "WS_PEER_KEY sets the token. Change the environment variable and restart the dashboard.",
                    )
                  : state?.has_token
                    ? t(
                        "Token created. If you replace it, update connected workstations.",
                      )
                    : t("Create a token to read status. Save it immediately.")}
              </p>
              {!state?.external && (
                <div className="controls">
                  <button
                    className="primary"
                    disabled={locked}
                    onClick={() => send("generate")}
                  >
                    <KeyRound />
                    {state?.has_token ? t("Replace token") : t("Create token")}
                  </button>
                  {state?.has_token && (
                    <button disabled={locked} onClick={() => send("revoke")}>
                      <Trash2 />
                      {t("Revoke")}
                    </button>
                  )}
                </div>
              )}
              {secret && (
                <div className="tokenBox">
                  <strong>{t("This token is shown only once")}</strong>
                  <code>{secret}</code>
                  <div className="controls">
                    <button
                      onClick={async () => {
                        try {
                          await navigator.clipboard.writeText(secret);
                          setCopied(true);
                        } catch {
                          setError("Copy the token manually");
                        }
                      }}
                    >
                      {copied ? <Check /> : <Copy />}
                      {copied ? t("Copied") : t("Copy")}
                    </button>
                    <button onClick={() => setSecret("")}>
                      <X />
                      {t("Hide")}
                    </button>
                  </div>
                </div>
              )}
            </section>
          </div>
        </>
      )}
    </main>
  );
}
