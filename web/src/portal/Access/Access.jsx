import React, { useEffect, useState } from "react";
import {
  KeyRound,
  Mail,
  Monitor,
  Plus,
  ShieldCheck,
  UsersRound,
} from "lucide-react";

import { EffectiveAccess } from "#portal/EffectiveAccess";
import { GrantEditor } from "#portal/GrantEditor";

import { PortalError } from "#features/portal/PortalError";

import { Confirmation } from "#ui/Confirmation";
import { CopyValue } from "#ui/CopyValue";
import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";
import { MultiPicker } from "#ui/MultiPicker";
import { Record } from "#ui/Record";
import { Toggle } from "#ui/Toggle";

import { useConfirmation } from "#hooks/useConfirmation";

import { t } from "#i18n";

import { AccessSource, AdminAction, BuiltinRole } from "#model/accessTypes";
import { date, sectionTitle } from "#model/portal";
import { SettingsPage } from "#model/portalTypes";

export function Access({ ctx, kind }) {
  const { api } = ctx;
  const [data, load] = useState(null);
  const [error, fail] = useState("");
  const [item, edit] = useState(null);
  const [creating, create] = useState(false);
  const [busy, wait] = useState(false);
  const confirmation = useConfirmation(ctx.route.path, busy);
  const [secret, reveal] = useState(null);
  const [decision, result] = useState(null);
  const [deleting, remove] = useState(false);
  const [revision, bump] = useState(0);
  useEffect(() => {
    const c = new AbortController();
    api("/admin", undefined, { signal: c.signal })
      .then(load)
      .catch((e) => fail(e));
    return () => c.abort();
  }, [revision]);
  const token = kind === SettingsPage.Tokens,
    invitation = kind === SettingsPage.Invitations,
    session = kind === SettingsPage.Sessions,
    role = kind === SettingsPage.Roles,
    group = kind === SettingsPage.Groups;
  async function revokeJoin(row) {
    if (
      !(await confirmation.ask({
        title: t("portal.revokeToken") + " · " + row.name,
        label: t("portal.revokeToken"),
      }))
    )
      return;
    wait(true);
    try {
      await api(
        "/enrollments/" + encodeURIComponent(row.id) + "/pending",
        undefined,
        { method: "DELETE" },
      );
      fail("");
    } catch (e) {
      fail(e);
    } finally {
      bump((r) => r + 1);
      wait(false);
    }
  }
  function open(row) {
    create(!row);
    edit(row || (role ? { grants: [] } : { [SettingsPage.Roles]: [] }));
    result(null);
    fail("");
    remove(false);
  }
  async function send(action, value) {
    wait(true);
    try {
      const response = await api("/admin", { kind, action, value });
      fail("");
      if (action === AdminAction.Effective) result(response);
      else {
        reveal(response.secret || response.link || null);
        edit(null);
        bump((r) => r + 1);
      }
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const icon = {
    [SettingsPage.Invitations]: Mail,
    [SettingsPage.Groups]: UsersRound,
    [SettingsPage.Tokens]: KeyRound,
    [SettingsPage.Sessions]: Monitor,
    [SettingsPage.Roles]: ShieldCheck,
  }[kind];
  const empty =
    {
      [SettingsPage.Invitations]: t("portal.noInvitationsYet"),
      [SettingsPage.Groups]: t("portal.noGroupsYet"),
      [SettingsPage.Tokens]: t("portal.noApiTokensYet"),
    }[kind] || t("common.noEntries");
  const readOnly = [AccessSource.Builtin, AccessSource.Yaml].includes(
    item?.source,
  );
  const names = {
    [BuiltinRole.Owner]: t("common.owner"),
    [BuiltinRole.Admin]: t("portal.administrator"),
    [BuiltinRole.Operator]: t("portal.operator"),
    [BuiltinRole.Developer]: t("portal.developer"),
    [BuiltinRole.Viewer]: t("portal.viewer"),
    [BuiltinRole.Auditor]: t("portal.auditor"),
  };
  const descriptions = {
    [BuiltinRole.Owner]: t("common.fullAccess"),
    [BuiltinRole.Admin]: t("portal.teamAndWorkspaceManagement"),
    [BuiltinRole.Operator]: t("portal.serviceControlAndLogs"),
    [BuiltinRole.Developer]: t("portal.logsAndRuntimeDetails"),
    [BuiltinRole.Viewer]: t("portal.viewResources"),
    [BuiltinRole.Auditor]: t("portal.auditLogAndHistory"),
  };
  const roles = data?.roles?.map((role) => ({
    id: role.id,
    name:
      role.source === AccessSource.Builtin && Object.hasOwn(names, role.id)
        ? names[role.id]
        : role.name || role.id,
  }));
  const roleName = (id) => roles?.find((role) => role.id === id)?.name || id;
  const rows = data?.[kind] || [];
  return (
    <div className="uiStack">
      <Confirmation request={confirmation} />
      <div className="pt-heading">
        <h2>{sectionTitle(kind)}</h2>
        {!session && data?.[kind] && (
          <button className="primary" onClick={() => open(null)}>
            <Plus />
            {t("common.add")}
          </button>
        )}
      </div>
      {error && !item && (
        <PortalError error={error} reauthenticate={ctx.reauthenticate} />
      )}
      {!rows.length && data && (
        <EmptyState icon={icon}>
          {data[kind] ? empty : t("diagnostic.operationDenied")}
        </EmptyState>
      )}
      <div>
        {rows.map((row) => {
          const title = row.name || row.user || row.email || row.id;
          const name =
            role && row.source === AccessSource.Builtin
              ? roleName(row.id)
              : title;
          const meta = [
            role && row.source === AccessSource.Builtin
              ? descriptions[row.id]
              : null,
            row.source === AccessSource.Yaml ? "YAML" : null,
            row.last_used
              ? t("common.lastUsed") + " · " + date(row.last_used)
              : null,
            row.expires
              ? t("common.expires") + " · " + date(row.expires)
              : null,
          ]
            .filter(Boolean)
            .join(" · ");
          return (
            <Record
              key={row.id}
              title={name}
              icon={icon}
              meta={meta}
              onClick={() => open(row)}
            >
              {row.disabled && (
                <span className="phase red">{t("common.disabled")}</span>
              )}
              {row.roles?.map((r) => (
                <span key={r} className="phase gray">
                  {roleName(r)}
                </span>
              ))}
              {role && row.source !== AccessSource.Builtin && (
                <small>
                  {row.grants?.some((g) => g.allow?.includes("*"))
                    ? t("common.fullAccess")
                    : t("portal.countRules", {
                        count: row.grants?.length || 0,
                      })}
                </small>
              )}
            </Record>
          );
        })}
      </div>
      {token && data?.enrollments && (
        <section className="uiStack">
          <h3>{t("portal.joinTokens")}</h3>
          <small>{t("portal.joinTokenHint")}</small>
          {!data.enrollments.length && (
            <EmptyState icon={KeyRound}>{t("common.noEntries")}</EmptyState>
          )}
          <div>
            {data.enrollments.map((row) => (
              <Record
                key={row.id}
                icon={KeyRound}
                title={row.name}
                meta={t("common.expires") + " · " + date(row.expires)}
              >
                <span className="phase gray">
                  {row.expires * 1000 <= Date.now()
                    ? t("sharing.expired")
                    : t("state.pending")}
                </span>
                <button disabled={busy} onClick={() => revokeJoin(row)}>
                  {t("common.revoke")}
                </button>
              </Record>
            ))}
          </div>
        </section>
      )}
      {secret && (
        <Drawer
          centered
          title={t("portal.copyThisValueNow")}
          close={() => reveal(null)}
        >
          <CopyValue
            value={secret}
            fallback={t("sharing.copyTheTokenManually")}
          />
        </Drawer>
      )}
      {item && (
        <Drawer
          wide={role || kind === SettingsPage.Users}
          title={sectionTitle(kind)}
          close={() => edit(null)}
        >
          {error && (
            <PortalError error={error} reauthenticate={ctx.reauthenticate} />
          )}
          {item.last_used && (
            <p>
              {t("common.lastUsed")} · {date(item.last_used)}
            </p>
          )}
          {item.expires && (
            <p>
              {t("common.expires")} · {date(item.expires)}
            </p>
          )}
          {!creating && (
            <strong>{item.name || item.email || item.user || item.id}</strong>
          )}
          {readOnly && (
            <span>
              {item.source === AccessSource.Yaml
                ? t("portal.managedInYaml")
                : t("portal.builtInRole")}
            </span>
          )}
          {!(session || ((token || invitation) && !creating)) && (
            <form
              className="uiStack"
              onSubmit={(e) => {
                e.preventDefault();
                const form = new FormData(e.currentTarget);
                const fields = {};
                if (form.has("identifier")) fields.id = form.get("identifier");
                for (const key of [
                  "name",
                  "account",
                  "email",
                  "days",
                  "disabled",
                ]) {
                  if (form.has(key)) fields[key] = form.get(key);
                }
                if (!fields.account) delete fields.account;
                if (fields.days)
                  fields.expires =
                    Math.floor(Date.now() / 1000) + Number(fields.days) * 86400;
                send(AdminAction.Save, {
                  ...item,
                  ...fields,
                  disabled: fields.disabled === "on",
                });
              }}
            >
              <fieldset className="uiStack" disabled={readOnly}>
                {!token && !invitation && (
                  <label className="uiField">
                    {t("portal.identifier")}
                    <input
                      name="identifier"
                      required
                      defaultValue={item.id}
                      readOnly={!creating}
                    />
                  </label>
                )}
                {invitation ? (
                  <label className="uiField">
                    {t("portal.email")}
                    <input type="email" name="email" required />
                  </label>
                ) : (
                  <label className="uiField">
                    {t("common.name")}
                    <input name="name" defaultValue={item.name} />
                  </label>
                )}
                {!role && (
                  <MultiPicker
                    label={t("portal.roles")}
                    items={roles}
                    values={item.roles}
                    allowCustom={!roles}
                    onChange={(roles) => edit({ ...item, roles })}
                  />
                )}
                {group && (
                  <MultiPicker
                    label={t("portal.oidcGroups")}
                    items={[
                      ...new Set(
                        (data.groups || []).flatMap((g) => g.external || []),
                      ),
                    ].map((id) => ({ id }))}
                    values={item.external}
                    allowCustom
                    onChange={(external) => edit({ ...item, external })}
                  />
                )}
                {(kind === SettingsPage.Users || invitation) && (
                  <MultiPicker
                    label={t("common.groups")}
                    items={data.groups}
                    values={item.groups}
                    allowCustom={!data.groups}
                    onChange={(groups) => edit({ ...item, groups })}
                  />
                )}
                {kind === SettingsPage.Users && (
                  <Toggle name="disabled" defaultChecked={item.disabled}>
                    {t("common.disabled")}
                  </Toggle>
                )}
                {token && (
                  <label className="uiField">
                    {t("portal.serviceAccount")}
                    <datalist id="service-accounts">
                      {[
                        ...new Set(
                          (data.tokens || [])
                            .map((t) => t.account)
                            .filter(Boolean),
                        ),
                      ].map((account) => (
                        <option key={account} value={account} />
                      ))}
                    </datalist>
                    <input
                      list="service-accounts"
                      name="account"
                      pattern="[a-zA-Z0-9_.\-]+"
                    />
                  </label>
                )}
                {token && (
                  <label className="uiField">
                    {t("portal.lifetimeInDays")}
                    <input
                      type="number"
                      min="1"
                      max="365"
                      name="days"
                      defaultValue="30"
                    />
                  </label>
                )}
                {role && (
                  <GrantEditor
                    entries={ctx.entries}
                    readOnly={readOnly}
                    grants={item.grants || []}
                    actions={data.actions || []}
                    update={(grants) => edit({ ...item, grants })}
                  />
                )}
              </fieldset>
              {!readOnly && (
                <button className="primary" disabled={busy}>
                  {t("common.save")}
                </button>
              )}
            </form>
          )}
          {kind === SettingsPage.Users && !creating && (
            <EffectiveAccess
              entries={ctx.entries}
              actions={data.actions}
              busy={busy}
              decision={decision}
              reset={() => result(null)}
              check={(scope) =>
                send(AdminAction.Effective, { id: item.id, ...scope })
              }
            />
          )}
          {token && !creating && (
            <button
              disabled={busy}
              onClick={() => send(AdminAction.Rotate, { id: item.id })}
            >
              {t("portal.rotate")}
            </button>
          )}
          {!creating && !readOnly && (
            <button
              disabled={busy}
              onClick={() =>
                deleting
                  ? send(AdminAction.Remove, { id: item.id })
                  : remove(true)
              }
            >
              {deleting ? t("portal.confirmRemoval") : t("common.remove")}
            </button>
          )}
        </Drawer>
      )}
    </div>
  );
}
