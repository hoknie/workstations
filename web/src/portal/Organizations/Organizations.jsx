import React, { useState } from "react";
import { Plus, Trash2 } from "lucide-react";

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

export function Organizations({ ctx }) {
  const { me, api, refresh, organizations } = ctx;
  const [code, issue] = useState("");
  const [busy, wait] = useState(false);
  const confirmation = useConfirmation(ctx.route.path, busy);
  const [error, fail] = useState(null);
  const [target, select] = useState(null);
  async function submit(request, form, id = null) {
    wait(true);
    select(id);
    fail(null);
    if (me.team) issue("");
    try {
      const result = await request();
      if (result?.code) issue(result.code);
      form?.reset();
      fail("");
      refresh();
    } catch (e) {
      fail(e);
    } finally {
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
            return (
              <section className="uiCard uiStack" key={o.id}>
                <a
                  href={
                    o.url +
                    "/" +
                    PortalPage.Settings +
                    "/" +
                    SettingsPage.Profile
                  }
                  rel="noreferrer"
                  target="_blank"
                >
                  {o.name}
                </a>
                <small>{o.url}</small>
                {o.connected && (
                  <button
                    onClick={() =>
                      ctx.route.go(
                        "/org/" + encodeURIComponent(o.id) + "/overview",
                      )
                    }
                  >
                    {t("common.overview")}
                  </button>
                )}
                {o.connected && (
                  <span className="phase green">{t("portal.connected")}</span>
                )}
                <button
                  type="button"
                  onClick={() =>
                    ctx.show({ type: DrawerKind.Agent, organization: o })
                  }
                >
                  {t("portal.connectTeam")}
                </button>
                {!o.connected && <p>{t("portal.pairHint")}</p>}
                {target === o.id && error && (
                  <PortalError
                    error={error}
                    reauthenticate={ctx.reauthenticate}
                  />
                )}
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
                  {!o.connected && (
                    <>
                      <input
                        name="code"
                        type="password"
                        autoComplete="off"
                        placeholder={t("portal.pairingCode")}
                        required
                      />
                      <button disabled={busy}>{t("portal.connect")}</button>
                    </>
                  )}
                  {o.connected && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        submit(() =>
                          api(path + "/session", undefined, {
                            method: "DELETE",
                          }),
                        )
                      }
                    >
                      {t("common.signOut")}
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
                        submit(() =>
                          api(path, undefined, { method: "DELETE" }),
                        );
                    }}
                  >
                    <Trash2 />
                  </button>
                </form>
              </section>
            );
          })}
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
            <label className="uiField">
              {t("common.name")}
              <input required name="name" />
            </label>
            <label className="uiField">
              {t("common.serverUrl")}
              <input required name="url" type="url" />
            </label>
            <button className="primary" disabled={busy}>
              <Plus />
              {t("portal.addOrganization")}
            </button>
          </form>
        </>
      )}
    </div>
  );
}
