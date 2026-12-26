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
import { PortalError } from "#portal/PortalError";

import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";
import { MultiPicker } from "#ui/MultiPicker";
import { Record } from "#ui/Record";
import { Toggle } from "#ui/Toggle";

import { t } from "#i18n";

import { date, sectionTitle } from "#model/portal";

export function Access({ ctx, kind }) {
  const { api } = ctx;
  const [data, load] = useState(null);
  const [error, fail] = useState("");
  const [item, edit] = useState(null);
  const [creating, create] = useState(false);
  const [busy, wait] = useState(false);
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
  const token = kind === "tokens",
    invitation = kind === "invitations",
    session = kind === "sessions",
    role = kind === "roles",
    group = kind === "groups";
  function open(row) {
    create(!row);
    edit(row || (role ? { grants: [] } : { roles: [] }));
    result(null);
    fail("");
    remove(false);
  }
  async function send(action, value) {
    wait(true);
    try {
      const response = await api("/admin", { kind, action, value });
      fail("");
      if (action === "effective") result(response);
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
    invitations: Mail,
    groups: UsersRound,
    tokens: KeyRound,
    sessions: Monitor,
    roles: ShieldCheck,
  }[kind];
  const empty =
    {
      invitations: t("portal.noInvitationsYet"),
      groups: t("portal.noGroupsYet"),
      tokens: t("portal.noApiTokensYet"),
    }[kind] || t("common.noEntries");
  const readOnly = ["builtin", "yaml"].includes(item?.source);
  const names = {
    owner: t("common.owner"),
    admin: t("portal.administrator"),
    operator: t("portal.operator"),
    developer: t("portal.developer"),
    viewer: t("portal.viewer"),
    auditor: t("portal.auditor"),
  };
  const descriptions = {
    owner: t("common.fullAccess"),
    admin: t("portal.teamAndWorkspaceManagement"),
    operator: t("portal.serviceControlAndLogs"),
    developer: t("portal.logsAndRuntimeDetails"),
    viewer: t("portal.viewResources"),
    auditor: t("portal.auditLogAndHistory"),
  };
  const roles = data?.roles?.map((role) => ({
    id: role.id,
    name:
      role.source === "builtin" && Object.hasOwn(names, role.id)
        ? names[role.id]
        : role.name || role.id,
  }));
  const roleName = (id) => roles?.find((role) => role.id === id)?.name || id;
  const rows = data?.[kind] || [];
  return (
    <div className="pt-stack">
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
            role && row.source === "builtin" ? roleName(row.id) : title;
          const meta = [
            role && row.source === "builtin" ? descriptions[row.id] : null,
            row.source === "yaml" ? "YAML" : null,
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
              {role && row.source !== "builtin" && (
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
      {secret && (
        <Drawer
          centered
          title={t("portal.copyThisValueNow")}
          close={() => reveal(null)}
        >
          <pre>{secret}</pre>
        </Drawer>
      )}
      {item && (
        <Drawer wide title={sectionTitle(kind)} close={() => edit(null)}>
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
              {item.source === "yaml"
                ? t("portal.managedInYaml")
                : t("portal.builtInRole")}
            </span>
          )}
          {!(session || ((token || invitation) && !creating)) && (
            <form
              className="pt-stack"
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
                send("save", {
                  ...item,
                  ...fields,
                  disabled: fields.disabled === "on",
                });
              }}
            >
              <fieldset className="pt-stack" disabled={readOnly}>
                {!token && !invitation && (
                  <label className="pt-field">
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
                  <label className="pt-field">
                    {t("portal.email")}
                    <input type="email" name="email" required />
                  </label>
                ) : (
                  <label className="pt-field">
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
                {(kind === "users" || invitation) && (
                  <MultiPicker
                    label={t("common.groups")}
                    items={data.groups}
                    values={item.groups}
                    allowCustom={!data.groups}
                    onChange={(groups) => edit({ ...item, groups })}
                  />
                )}
                {kind === "users" && (
                  <Toggle name="disabled" defaultChecked={item.disabled}>
                    {t("common.disabled")}
                  </Toggle>
                )}
                {token && (
                  <label className="pt-field">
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
                  <label className="pt-field">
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
          {kind === "users" && !creating && (
            <EffectiveAccess
              entries={ctx.entries}
              actions={data.actions}
              busy={busy}
              decision={decision}
              reset={() => result(null)}
              check={(scope) => send("effective", { id: item.id, ...scope })}
            />
          )}
          {token && !creating && (
            <button
              disabled={busy}
              onClick={() => send("rotate", { id: item.id })}
            >
              {t("portal.rotate")}
            </button>
          )}
          {!creating && !readOnly && (
            <button
              disabled={busy}
              onClick={() =>
                deleting ? send("remove", { id: item.id }) : remove(true)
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
