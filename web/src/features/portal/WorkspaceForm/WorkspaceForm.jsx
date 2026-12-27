import React, { useState } from "react";

import { PortalError } from "#features/portal/PortalError";
import { WorkspaceFields } from "#features/portal/WorkspaceFields";

import { Confirmation } from "#ui/Confirmation";
import { CopyValue } from "#ui/CopyValue";
import { Drawer } from "#ui/Drawer";
import { Select } from "#ui/Select";

import { useDraftGuard } from "#hooks/useDraftGuard";

import { t } from "#i18n";

import { date } from "#model/portal";
import { ConnectionKind, PortalPage, SettingsPage } from "#model/portalTypes";

import "./WorkspaceForm.css";

const command = "ws portal catalog workspace add ./workspace.yaml";
export function WorkspaceForm({ entry, ctx, close }) {
  const { api, me, refresh } = ctx;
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
  const [dirty, mark] = useState(false);
  const { confirmation, dismiss, allow } = useDraftGuard({
    dirty: dirty && !ticket,
    busy: pending,
    route: ctx.route,
    close,
  });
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
      else close();
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  return (
    <Drawer
      centered
      title={entry ? t("portal.editWorkspace") : t("portal.addWorkspace")}
      close={dismiss}
    >
      <Confirmation request={confirmation} />
      {ticket ? (
        <div className="uiStack">
          <p>{t("portal.copyThisOneTimeTokenNow")}</p>
          <CopyValue
            value={ticket.token}
            fallback={t("sharing.copyTheTokenManually")}
          />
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
              close();
              ctx.route.go(
                "/" + PortalPage.Administration + "/" + SettingsPage.Tokens,
              );
            }}
          >
            {t("portal.joinTokens")}
          </button>
        </div>
      ) : (
        <form
          onChange={(e) => {
            if (e.target.name) mark(true);
          }}
          onSubmit={submit}
          className="uiStack workspaceForm"
        >
          <fieldset className="uiStack" disabled={pending}>
            {!entry && (
              <label className="uiField">
                {t("portal.connection")}
                <Select
                  value={type}
                  onChange={async (e) => {
                    const next = e.target.value;
                    if (dirty && !(await allow())) return;
                    mark(false);
                    changeCapabilities([]);
                    choose(next);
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
                  key={type}
                  ctx={ctx}
                  entry={entry}
                  reverse={type === ConnectionKind.Reverse}
                  capabilities={capabilities}
                  changeCapabilities={(values) => {
                    mark(true);
                    changeCapabilities(values);
                  }}
                  markDirty={() => mark(true)}
                />
              </>
            )}
            {error && (
              <PortalError error={error} reauthenticate={ctx.reauthenticate} />
            )}
          </fieldset>
          <div className="controls">
            <button type="button" disabled={pending} onClick={dismiss}>
              {t("common.close")}
            </button>
            {type === ConnectionKind.Local ? (
              <button
                type="button"
                className="primary"
                onClick={() => {
                  refresh();
                  close();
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
      )}
    </Drawer>
  );
}
