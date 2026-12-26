import React, { useState } from "react";

import { PortalError } from "#portal/PortalError";
import { WorkspaceFields } from "#portal/WorkspaceFields";

import { CopyValue } from "#ui/CopyValue";
import { Select } from "#ui/Select";

import { t } from "#i18n";

import { date } from "#model/portal";
import { ConnectionKind, PortalPage, SettingsPage } from "#model/portalTypes";

import "./WorkspaceForm.css";

const command = "ws portal catalog workspace add ./workspace.yaml";
export function WorkspaceForm({ entry, ctx }) {
  const { api, me, refresh, show } = ctx;
  const [type, choose] = useState(
    entry
      ? ConnectionKind.Edit
      : me.team
        ? ConnectionKind.Remote
        : ConnectionKind.Local,
  );
  const [capabilities, changeCapabilities] = useState(
    entry?.capabilities || [],
  );
  const [error, fail] = useState("");
  const [pending, wait] = useState(false);
  const [ticket, set] = useState(null);
  async function submit(e) {
    e.preventDefault();
    if (type === ConnectionKind.Local || pending) return;
    wait(true);
    const values = Object.fromEntries(new FormData(e.target));
    if (entry) values.id = entry.id;
    if (type !== ConnectionKind.Reverse) values.capabilities = capabilities;
    try {
      const result = await api(
        type === ConnectionKind.Reverse ? "/enrollments" : "/workspaces",
        values,
      );
      refresh();
      if (type === ConnectionKind.Reverse) set(result);
      else show(null);
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  if (ticket)
    return (
      <div className="uiStack">
        <p>{t("portal.copyThisOneTimeTokenNow")}</p>
        <CopyValue value={ticket.token} />
        <small>
          {t("common.expires")} · {date(ticket.expires)}
        </small>
        <p>{t("portal.joinViaPersonal")}</p>
        <details className="uiDisclosure">
          <summary>{t("portal.copyJoinCommand")}</summary>
          <p>{t("portal.agentJoinInstructions")}</p>
          <CopyValue
            label={t("portal.copyJoinCommand")}
            fallback={t("portal.copyJoinCommand")}
            value={`ws portal catalog join ${location.origin} --workspace ./workspace.yaml --token env:WS_JOIN_TOKEN`}
          />
        </details>
        <button
          type="button"
          onClick={() => {
            show(null);
            ctx.route.go(
              "/" + PortalPage.Administration + "/" + SettingsPage.Tokens,
            );
          }}
        >
          {t("portal.joinTokens")}
        </button>
      </div>
    );
  return (
    <form onSubmit={submit} className="uiStack workspaceForm">
      <fieldset className="uiStack" disabled={pending}>
        {!entry && (
          <label className="uiField">
            {t("portal.connection")}
            <Select
              value={type}
              onChange={(e) => {
                choose(e.target.value);
                fail("");
              }}
            >
              {!me.team && (
                <option value={ConnectionKind.Local}>
                  {t("portal.localFile")}
                </option>
              )}
              <option value={ConnectionKind.Remote}>
                {t("portal.remoteApi")}
              </option>
              {me.team && (
                <option value={ConnectionKind.Reverse}>
                  {t("portal.outboundConnection")}
                </option>
              )}
            </Select>
          </label>
        )}
        {type === ConnectionKind.Local ? (
          <>
            <p>{t("portal.registerHint")}</p>
            <pre>{command}</pre>
          </>
        ) : (
          <>
            {type === ConnectionKind.Remote && (
              <div className="uiFields">
                <label className="uiField">
                  {t("common.serverUrl")}
                  <input
                    type="url"
                    name="url"
                    autoComplete="off"
                    placeholder={t("portal.urlExample")}
                    required
                  />
                  <small>{t("portal.serverHint")}</small>
                </label>
                <label className="uiField">
                  {t("portal.accessToken")}
                  <input
                    name="token"
                    autoComplete="off"
                    type="password"
                    required
                  />
                </label>
              </div>
            )}
            <WorkspaceFields
              ctx={ctx}
              entry={entry}
              reverse={type === ConnectionKind.Reverse}
              capabilities={capabilities}
              changeCapabilities={changeCapabilities}
            />
          </>
        )}
        {error && (
          <PortalError error={error} reauthenticate={ctx.reauthenticate} />
        )}
      </fieldset>
      <div className="controls">
        <button type="button" disabled={pending} onClick={() => show(null)}>
          {t("common.close")}
        </button>
        {type === ConnectionKind.Local ? (
          <button
            type="button"
            className="primary"
            onClick={() => {
              refresh();
              show(null);
            }}
          >
            {t("common.refresh")}
          </button>
        ) : (
          <button
            type="submit"
            disabled={pending || !!error?.reauth}
            className="primary"
          >
            {type === ConnectionKind.Reverse
              ? t("common.createToken")
              : t("common.save")}
          </button>
        )}
      </div>
    </form>
  );
}
