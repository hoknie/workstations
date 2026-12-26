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

import { ServerAction } from "#model/operations";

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
      <h1>{t("sharing.admin")}</h1>
      <p>{t("sharing.description")}</p>
      {preview ? (
        <div className="tip">
          <ShieldCheck />
          {t("sharing.preview")}
        </div>
      ) : (
        <>
          {(!online || error) && (
            <p role="alert">
              {serverMessage(error) || t("sharing.dashboardDisconnected")}
            </p>
          )}
          <div className="pageGrid">
            <section>
              <h2>
                <Radio />
                {t("sharing.serverMode")}
              </h2>
              <p>
                {t("sharing.apiHint")} {t("sharing.tokenPermissions")}
              </p>
              <button
                role="switch"
                aria-label={t("sharing.serverMode")}
                aria-checked={!!state?.enabled}
                disabled={locked}
                onClick={() =>
                  send(
                    state.enabled ? ServerAction.Disable : ServerAction.Enable,
                  )
                }
              >
                <span className="switchTrack" />
                {!state
                  ? t("common.loading")
                  : state.enabled
                    ? t("common.enabled")
                    : t("common.disabled")}
              </button>
              {state?.overridden && (
                <button
                  className="link"
                  disabled={locked}
                  onClick={() => send(ServerAction.Reset)}
                >
                  {t("sharing.restoreYamlSetting")}
                </button>
              )}
              <div className="apiPath">
                <strong>GET</strong>{" "}
                {state?.url || location.origin + "/api/v1/snapshot"}
              </div>
              <small>
                {state?.listen_error
                  ? t("sharing.startupFailed")
                  : ready
                    ? t("sharing.bearerTokenAccess")
                    : state?.enabled
                      ? t("sharing.createATokenToAllowAccess")
                      : t("sharing.accessBlocked")}{" "}
                -{" "}
                {state?.host
                  ? t("sharing.interfaceHostPortPort", state)
                  : t("sharing.localhostOnly")}
              </small>
            </section>
            <section>
              <h2>
                <KeyRound />
                {t("portal.accessToken")}
              </h2>
              <p>
                {state?.external
                  ? t("sharing.externalToken")
                  : state?.has_token
                    ? t("sharing.created")
                    : t("sharing.tokenHint")}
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
                          ServerAction.Generate,
                          undefined,
                          undefined,
                          Number(ttl) || undefined,
                        )
                      }
                    >
                      <KeyRound />
                      {state?.has_token
                        ? t("common.replaceToken")
                        : t("common.createToken")}
                    </button>
                    {state?.has_token && (
                      <button
                        disabled={locked}
                        onClick={() => send(ServerAction.Revoke)}
                      >
                        <Trash2 />
                        {t("common.revoke")}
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
                {t("sharing.thisTokenIsShownOnlyOnce")} {issuedName}
              </strong>
              <code>{secret}</code>
              <div className="controls">
                <button
                  onClick={async () => {
                    try {
                      await navigator.clipboard.writeText(secret);
                      setCopied(true);
                    } catch {
                      setError("sharing.copyTheTokenManually");
                    }
                  }}
                >
                  {copied ? <Check /> : <Copy />}
                  {copied ? t("common.copied") : t("common.copy")}
                </button>
                <button onClick={hide}>
                  <X />
                  {t("common.hide")}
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
