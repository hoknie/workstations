import React, { useState } from "react";
import {
  Building2,
  CheckCircle2,
  ChevronRight,
  ExternalLink,
  KeyRound,
  LogOut,
  Network,
  Plus,
  Trash2,
} from "lucide-react";

import { FeedError } from "#features/portal/FeedError";
import { PortalError } from "#features/portal/PortalError";

import { Confirmation } from "#ui/Confirmation";
import { CopyValue } from "#ui/CopyValue";

import { useConfirmation } from "#hooks/useConfirmation";

import { t } from "#i18n";

import {
  DrawerKind,
  PortalPage,
  SettingsPage,
  TicketKind,
} from "#model/portalTypes";

import "./Organizations.css";

export function Organizations({ ctx }) {
  const { me, api, refresh, organizations } = ctx;
  const [adding, setAdding] = useState(false);
  const [code, issue] = useState("");
  const [pairing, setPairing] = useState(null);
  const [busy, wait] = useState(false);
  const confirmation = useConfirmation(ctx.route.path, busy);
  const [error, fail] = useState(null);
  const [target, select] = useState(null);
  async function submit(request, form, id = null) {
    wait(true);
    select(id);
    setPairing(form ? id : null);
    fail(null);
    if (me.team) issue("");
    try {
      const result = await request();
      if (result?.code) issue(result.code);
      form?.reset();
      if (form && !id) setAdding(false);
      fail("");
      refresh();
    } catch (e) {
      fail(e);
    } finally {
      setPairing(null);
      wait(false);
    }
  }
  return (
    <div className="uiStack">
      <Confirmation request={confirmation} />
      {ctx.errors.organizations && (
        <FeedError error={ctx.errors.organizations} retry={refresh} />
      )}
      {error && !target && (
        <PortalError error={error} reauthenticate={ctx.reauthenticate} />
      )}
      {me.team ? (
        <>
          <button
            disabled={busy}
            onClick={() => submit(() => api("/pair", {}))}
          >
            {t("portal.createPairingCode")}
          </button>
          {code && (
            <CopyValue value={code} fallback={t("portal.pairingCode")} />
          )}
        </>
      ) : (
        <>
          {organizations.map((o) => {
            const path = "/organizations/" + encodeURIComponent(o.id);
            const connecting = pairing === o.id;
            const profile =
              o.url + "/" + PortalPage.Settings + "/" + SettingsPage.Profile;
            return (
              <section
                className="uiCard uiStack organizationConnection"
                key={o.id}
              >
                <div className="controls organizationHeader">
                  <Building2 />
                  <div className="organizationIdentity">
                    <strong>{o.name}</strong>
                    <a href={profile} rel="noreferrer" target="_blank">
                      {o.url} <ExternalLink />
                    </a>
                  </div>
                  <span
                    role="status"
                    className={o.connected ? "phase green" : "phase orange"}
                  >
                    {o.connected ? <CheckCircle2 /> : <KeyRound />}
                    {o.connected
                      ? t("portal.connected")
                      : connecting
                        ? t("portal.connectingOrganization")
                        : t("portal.awaitingCode")}
                  </span>
                </div>
                {!o.connected && (
                  <div className="organizationGuide">
                    <a href={profile} rel="noreferrer" target="_blank">
                      {t("portal.openTeamProfile")} <ExternalLink />
                    </a>
                    <p>{t("portal.pairHint")}</p>
                  </div>
                )}
                {target === o.id && error && (
                  <PortalError
                    error={error}
                    reauthenticate={ctx.reauthenticate}
                  />
                )}
                {!o.connected && (
                  <form
                    className="controls"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const code = new FormData(e.target).get("code").trim();
                      if (code.startsWith(TicketKind.Join + ".")) {
                        fail(null);
                        e.target.reset();
                        ctx.show({
                          type: DrawerKind.Agent,
                          organization: o,
                          token: code,
                        });
                        return;
                      }
                      if (
                        Object.values(TicketKind).some((kind) =>
                          code.startsWith(kind + "."),
                        )
                      ) {
                        select(o.id);
                        fail(new Error(t("portal.agentTokenInsteadOfCode")));
                        e.target.reset();
                        return;
                      }
                      submit(
                        () => api(path + "/session", { code }),
                        e.target,
                        o.id,
                      );
                    }}
                  >
                    <input
                      name="code"
                      type="password"
                      autoComplete="off"
                      aria-label={t("portal.pairingCode")}
                      placeholder={t("portal.pairingCode")}
                      disabled={busy}
                      required
                    />
                    <button className="primary" disabled={busy}>
                      {connecting
                        ? t("portal.connectingOrganization")
                        : t("portal.connect")}
                    </button>
                  </form>
                )}
                <div className="controls organizationActions">
                  {o.connected && (
                    <button
                      className="primary"
                      onClick={() =>
                        ctx.route.go(
                          "/org/" + encodeURIComponent(o.id) + "/overview",
                        )
                      }
                    >
                      {t("common.overview")} <ChevronRight />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() =>
                      ctx.show({ type: DrawerKind.Agent, organization: o })
                    }
                  >
                    <Network /> {t("portal.connectTeam")}
                  </button>
                  {o.connected && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        submit(
                          () =>
                            api(path + "/session", undefined, {
                              method: "DELETE",
                            }),
                          null,
                          o.id,
                        )
                      }
                    >
                      <LogOut /> {t("common.signOut")}
                    </button>
                  )}
                  <button
                    type="button"
                    className="icon"
                    aria-label={t("common.remove")}
                    disabled={busy}
                    onClick={async () => {
                      if (
                        await confirmation.ask({
                          title: t("portal.confirmRemoval") + " · " + o.name,
                          label: t("common.remove"),
                        })
                      )
                        submit(
                          () => api(path, undefined, { method: "DELETE" }),
                          null,
                          o.id,
                        );
                    }}
                  >
                    <Trash2 />
                  </button>
                </div>
              </section>
            );
          })}
          {organizations.length > 0 && !adding ? (
            <button onClick={() => setAdding(true)}>
              <Plus />
              {t("portal.addOrganization")}
            </button>
          ) : (
            <form
              className="uiStack"
              onSubmit={(e) => {
                e.preventDefault();
                submit(
                  () =>
                    api(
                      "/organizations",
                      Object.fromEntries(new FormData(e.target)),
                    ),
                  e.target,
                );
              }}
            >
              <p className="organizationHint">{t("portal.organizationHint")}</p>
              <div className="uiFields">
                <label className="uiField">
                  {t("common.name")}
                  <input required name="name" />
                </label>
                <label className="uiField">
                  {t("common.serverUrl")}
                  <input required name="url" type="url" />
                </label>
              </div>
              <div className="controls">
                <button className="primary" disabled={busy}>
                  <Plus />
                  {t("portal.addOrganization")}
                </button>
                {organizations.length > 0 && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => setAdding(false)}
                  >
                    {t("common.cancel")}
                  </button>
                )}
              </div>
            </form>
          )}
        </>
      )}
    </div>
  );
}
