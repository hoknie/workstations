import React, { useState } from "react";
import { Link2, Unlink } from "lucide-react";

import { FeedError } from "#features/portal/FeedError";
import { PortalError } from "#features/portal/PortalError";

import { Confirmation } from "#ui/Confirmation";
import { Drawer } from "#ui/Drawer";
import { Select } from "#ui/Select";
import { Toggle } from "#ui/Toggle";

import { useDraftGuard } from "#hooks/useDraftGuard";

import { t } from "#i18n";

import { ConnectionKind, TicketKind } from "#model/portalTypes";

export function WorkspaceAgent({ ctx, drawer, close }) {
  const { entries, organizations, api, refresh } = ctx;
  const [id, choose] = useState(drawer.entry?.id || "");
  const [url, setUrl] = useState(drawer.organization?.url || "");
  const [busy, wait] = useState(false);
  const [error, fail] = useState(null);
  const [confirmed, confirm] = useState(false);
  const entry = entries.find((e) => e.id === id);
  const available = entries.filter(
    (e) => !e.organization_id && e.kind === ConnectionKind.Local && !e.agent,
  );
  const link = entry?.agent;
  const origin = url.trim();
  const [dirty, mark] = useState(!!drawer.token);
  const { confirmation, dismiss } = useDraftGuard({
    dirty,
    busy,
    route: ctx.route,
    close,
  });
  async function submit(event) {
    event.preventDefault();
    if (!entry || busy) return;
    const path = "/workspaces/" + encodeURIComponent(id) + "/agent";
    const token = new FormData(event.currentTarget).get("token")?.trim();
    fail(null);
    wait(true);
    try {
      if (link) await api(path, undefined, { method: "DELETE" });
      else {
        if (!confirmed || !token?.startsWith(TicketKind.Join + "."))
          throw new Error(t("portal.invalidJoinToken"));
        await api(path, { url: origin, token });
      }
      refresh();
      close();
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  return (
    <Drawer
      centered
      title={link ? t("portal.teamConnection") : t("portal.connectTeam")}
      close={dismiss}
    >
      <Confirmation request={confirmation} />
      {ctx.errors.organizations && (
        <FeedError error={ctx.errors.organizations} retry={refresh} />
      )}
      <form
        onChange={() => mark(true)}
        onSubmit={submit}
        className="uiStack workspaceForm"
      >
        <fieldset className="uiStack" disabled={busy}>
          {drawer.entry ? (
            <strong>{drawer.entry.name}</strong>
          ) : (
            <label className="uiField">
              {t("common.workspace")}
              <Select
                required
                value={id}
                onChange={(e) => {
                  choose(e.target.value);
                  confirm(false);
                }}
              >
                <option value="" disabled>
                  {t("portal.chooseLocal")}
                </option>
                {available.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}
                  </option>
                ))}
              </Select>
            </label>
          )}
          {link ? (
            <>
              <strong>{link.url}</strong>
              <p>
                {link.stopped
                  ? t("portal.agentStopped")
                  : link.online
                    ? t("portal.connected")
                    : t("portal.connecting")}
              </p>
              <small>{t("portal.agentDisconnectHint")}</small>
            </>
          ) : !drawer.entry && !available.length ? (
            <p>{t("portal.noLocal")}</p>
          ) : (
            <>
              {drawer.organization ? (
                <strong>{origin}</strong>
              ) : (
                <>
                  {organizations.length > 0 && (
                    <label className="uiField">
                      {t("portal.organization")}
                      <Select
                        value={
                          organizations.find((o) => o.url === url)?.url || ""
                        }
                        onChange={(e) => {
                          setUrl(e.target.value);
                          confirm(false);
                        }}
                      >
                        <option value="">{t("common.serverUrl")}</option>
                        {organizations.map((o) => (
                          <option key={o.id} value={o.url}>
                            {o.name}
                          </option>
                        ))}
                      </Select>
                    </label>
                  )}
                  <label className="uiField">
                    {t("common.serverUrl")}
                    <input
                      type="url"
                      required
                      value={url}
                      onChange={(e) => {
                        setUrl(e.target.value);
                        confirm(false);
                      }}
                    />
                  </label>
                </>
              )}
              <label className="uiField">
                {t("portal.joinToken")}
                <input
                  name="token"
                  type="password"
                  required
                  autoComplete="off"
                  defaultValue={drawer.token || ""}
                />
              </label>
              <small>{t("portal.joinFromPersonal")}</small>
              <Toggle
                required
                checked={confirmed}
                onChange={(e) => confirm(e.target.checked)}
              >
                {t("portal.trustTeam")}
              </Toggle>
            </>
          )}
          {error && <PortalError error={error} />}
          <div className="controls">
            <button type="button" onClick={dismiss}>
              {t("common.cancel")}
            </button>
            {link ? (
              <button className="danger">
                <Unlink />
                {t("portal.disconnectTeam")}
              </button>
            ) : (
              <button
                className="primary"
                disabled={!confirmed || !entry || !origin}
              >
                <Link2 />
                {t("portal.connect")}
              </button>
            )}
          </div>
        </fieldset>
      </form>
    </Drawer>
  );
}
