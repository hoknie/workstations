import React, { useEffect, useRef, useState } from "react";
import {
  Check,
  Copy,
  KeyRound,
  Radio,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";

import { Expiry } from "#pages/Admin/Expiry";
import { Lifetime } from "#pages/Admin/Lifetime";
import { TokenPermissions } from "#pages/Admin/TokenPermissions";

import { Confirmation } from "#ui/Confirmation";

import { useAdmin } from "#hooks/useAdmin";

import { serverMessage, t } from "#i18n";

import "./Admin.css";

export function Admin({ resources, socket, online, preview, change }) {
  const {
    state,
    confirmation,
    error,
    setError,
    secret,
    issuedName,
    hide,
    copied,
    setCopied,
    send,
    locked,
    ready,
  } = useAdmin(socket, online, preview, change);
  const [ttl, setTtl] = useState("2592000");
  const result = useRef(null);
  useEffect(() => {
    if (secret) result.current?.scrollIntoView({ block: "nearest" });
  }, [secret]);
  return (
    <main className="pageSheet">
      <Confirmation request={confirmation} />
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
                {t("Named tokens can also grant access to logs and controls.")}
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
              {state?.has_token && (
                <p>
                  <Expiry entry={state} />
                </p>
              )}
              {!state?.external && (
                <>
                  {" "}
                  <Lifetime
                    value={ttl}
                    change={setTtl}
                    locked={locked}
                    rotate={state?.has_token}
                  />
                  <div className="controls">
                    <button
                      className="primary"
                      disabled={locked}
                      onClick={() =>
                        send(
                          "generate",
                          undefined,
                          undefined,
                          Number(ttl) || undefined,
                        )
                      }
                    >
                      <KeyRound />
                      {state?.has_token
                        ? t("Replace token")
                        : t("Create token")}
                    </button>
                    {state?.has_token && (
                      <button disabled={locked} onClick={() => send("revoke")}>
                        <Trash2 />
                        {t("Revoke")}
                      </button>
                    )}
                  </div>
                </>
              )}
            </section>
          </div>
          {secret && (
            <div className="tokenBox" ref={result} role="status">
              <strong>
                {t("This token is shown only once")} {issuedName}
              </strong>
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
                <button onClick={hide}>
                  <X />
                  {t("Hide")}
                </button>
              </div>
            </div>
          )}
          {state && (
            <TokenPermissions
              error={error}
              titles={new Map(resources.map((row) => [row.name, row.title]))}
              state={state}
              locked={locked}
              send={send}
            />
          )}
        </>
      )}
    </main>
  );
}
