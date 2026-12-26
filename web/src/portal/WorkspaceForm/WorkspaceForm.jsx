import React, { useState } from "react";

import { WorkspaceFields } from "#portal/WorkspaceFields";

import { Select } from "#ui/Select";

import { t } from "#i18n";

import { date } from "#model/portal";

import "./WorkspaceForm.css";

const command = "ws portal workspace add ./workspace.yaml";
export function WorkspaceForm({ entry, ctx }) {
  const { api, me, refresh, show } = ctx;
  const [type, choose] = useState(
    entry ? "edit" : me.team ? "remote" : "local",
  );
  const [capabilities, changeCapabilities] = useState(
    entry?.capabilities || [],
  );
  const [error, fail] = useState("");
  const [pending, wait] = useState(false);
  const [ticket, set] = useState(null);
  async function submit(e) {
    e.preventDefault();
    if (type === "local" || pending) return;
    wait(true);
    const values = Object.fromEntries(new FormData(e.target));
    if (entry) values.id = entry.id;
    if (type !== "reverse") values.capabilities = capabilities;
    try {
      const result = await api(
        type === "reverse" ? "/enrollments" : "/workspaces",
        values,
      );
      refresh();
      if (type === "reverse") set(result);
      else show(null);
    } catch (e) {
      fail(e.message);
    } finally {
      wait(false);
    }
  }
  if (ticket)
    return (
      <div className="pt-stack">
        <p>{t("portal.copyThisOneTimeTokenNow")}</p>
        <pre>{ticket.token}</pre>
        <small>
          {t("common.expires")} · {date(ticket.expires)}
        </small>
      </div>
    );
  return (
    <form onSubmit={submit} className="pt-stack workspaceForm">
      <fieldset className="pt-stack" disabled={pending}>
        {!entry && (
          <label className="pt-field">
            {t("portal.connection")}
            <Select
              value={type}
              onChange={(e) => {
                choose(e.target.value);
                fail("");
              }}
            >
              {!me.team && (
                <option value="local">{t("portal.localFile")}</option>
              )}
              <option value="remote">{t("portal.remoteApi")}</option>
              {me.team && (
                <option value="reverse">
                  {t("portal.outboundConnection")}
                </option>
              )}
            </Select>
          </label>
        )}
        {type === "local" ? (
          <>
            <p>{t("portal.registerHint")}</p>
            <pre>{command}</pre>
          </>
        ) : (
          <>
            {type === "remote" && (
              <div className="pt-fields">
                <label className="pt-field">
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
                <label className="pt-field">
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
              reverse={type === "reverse"}
              capabilities={capabilities}
              changeCapabilities={changeCapabilities}
            />
          </>
        )}
        {error && <p role="alert">{error}</p>}
      </fieldset>
      <div className="controls">
        <button type="button" disabled={pending} onClick={() => show(null)}>
          {t("common.close")}
        </button>
        {type === "local" ? (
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
          <button type="submit" disabled={pending} className="primary">
            {type === "reverse" ? t("common.createToken") : t("common.save")}
          </button>
        )}
      </div>
    </form>
  );
}
