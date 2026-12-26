import React, { useEffect, useState } from "react";
import {
  Archive,
  ArrowDownToLine,
  Bell,
  Building2,
  History,
  KeyRound,
  LogOut,
  Mail,
  Monitor,
  Plus,
  Server,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
  UserRound,
  Users,
  UsersRound,
} from "lucide-react";

import { Access } from "#portal/Access";
import { Audit } from "#portal/Audit";
import { NotificationSettings } from "#portal/NotificationSettings";
import { Organizations } from "#portal/Organizations";
import { PortalConfig } from "#portal/PortalConfig";
import { PortalError } from "#portal/PortalError";
import { SystemInfo } from "#portal/SystemInfo";

import { EmptyState } from "#ui/EmptyState";
import { LanguageSelector } from "#ui/LanguageSelector";
import { Record } from "#ui/Record";
import { Select } from "#ui/Select";
import { ThemeSelector } from "#ui/ThemeSelector";
import { Toggle } from "#ui/Toggle";

import { t } from "#i18n";

import { actorName, date, sectionTitle } from "#model/portal";
import { PortalPage, SettingsPage } from "#model/portalTypes";

import { download } from "#api/portal";

export function PortalSettings({ ctx }) {
  const { api, route, me, prefs, preferences, entries, logout } = ctx;
  const admin = [PortalPage.Administration, PortalPage.Organization].includes(
    route.page,
  );
  const people = [
    SettingsPage.Users,
    SettingsPage.Groups,
    SettingsPage.Roles,
    SettingsPage.Invitations,
    SettingsPage.Tokens,
    SettingsPage.Sessions,
  ];
  const sections = admin
    ? [
        ...(me.admin
          ? [
              SettingsPage.General,
              ...(me.team ? people : []),
              SettingsPage.Backups,
              SettingsPage.System,
            ]
          : []),
        ...(me.audit ? [SettingsPage.Audit] : []),
      ]
    : [
        SettingsPage.Profile,
        SettingsPage.Notifications,
        ...(me.team ? [SettingsPage.Sessions] : [SettingsPage.Organizations]),
        SettingsPage.Preferences,
      ];
  const page =
    !admin && route.id === SettingsPage.Appearance
      ? SettingsPage.Profile
      : (route.page === PortalPage.Organization ? route.view : route.id) ||
        sections[0];
  const [rows, set] = useState(null);
  const [error, fail] = useState("");
  const [busy, wait] = useState(false);
  const [revision, bump] = useState(0);
  useEffect(() => {
    if (
      !sections.includes(page) ||
      ![
        SettingsPage.Audit,
        SettingsPage.Backups,
        SettingsPage.System,
        SettingsPage.Sessions,
      ].includes(page) ||
      (admin && page === SettingsPage.Sessions)
    )
      return;
    const controller = new AbortController();
    api("/" + page, undefined, { signal: controller.signal })
      .then(set)
      .catch((e) => fail(e));
    return () => controller.abort();
  }, [revision]);
  async function run(fn) {
    wait(true);
    try {
      await fn();
      bump((r) => r + 1);
      fail("");
    } catch (e) {
      fail(e);
    } finally {
      wait(false);
    }
  }
  const checkbox = (field, label) => (
    <Toggle
      key={field}
      checked={!!prefs[field]}
      onChange={(e) => preferences({ [field]: e.target.checked })}
    >
      {label}
    </Toggle>
  );
  const title = admin ? t("portal.administration") : t("portal.settings");
  const icons = {
    [SettingsPage.General]: Settings,
    [SettingsPage.Users]: Users,
    [SettingsPage.Groups]: UsersRound,
    [SettingsPage.Roles]: ShieldCheck,
    [SettingsPage.Invitations]: Mail,
    [SettingsPage.Tokens]: KeyRound,
    [SettingsPage.Sessions]: Monitor,
    [SettingsPage.Backups]: Archive,
    [SettingsPage.System]: Server,
    [SettingsPage.Audit]: History,
    [SettingsPage.Profile]: UserRound,
    [SettingsPage.Notifications]: Bell,
    [SettingsPage.Organizations]: Building2,
    [SettingsPage.Preferences]: SlidersHorizontal,
  };
  function navigate(section) {
    const root =
      route.page === PortalPage.Organization
        ? "/org/" + encodeURIComponent(route.id)
        : "/" + route.page;
    route.go(root + "/" + section);
  }
  return (
    <main className="pt-main">
      <div className="pt-heading">
        <h1>{title}</h1>
      </div>
      <div className="pt-options">
        <div className="pt-stack pt-settings-nav">
          {sections.map((s) => {
            const Icon = icons[s];
            return (
              <button
                key={s}
                aria-current={s === page ? "page" : undefined}
                onClick={() => navigate(s)}
              >
                <Icon />
                {sectionTitle(s)}
              </button>
            );
          })}
        </div>
        <Select
          fieldClassName="pt-settings-select"
          aria-label={title}
          value={page}
          onChange={(e) => navigate(e.target.value)}
        >
          {sections.map((s) => (
            <option value={s} key={s}>
              {sectionTitle(s)}
            </option>
          ))}
        </Select>
        <section className="pt-panel pt-stack">
          {error && (
            <PortalError error={error} reauthenticate={ctx.reauthenticate} />
          )}
          {!sections.includes(page) ? (
            <p>{t("diagnostic.operationDenied")}</p>
          ) : admin && people.includes(page) ? (
            <Access ctx={ctx} kind={page} />
          ) : (
            <>
              <h2>{sectionTitle(page)}</h2>
              {page === SettingsPage.Profile && (
                <>
                  <Record
                    title={me.name}
                    meta={
                      <span title={me.id}>
                        {[
                          me.organization || t("common.personal"),
                          actorName(me.id),
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                    }
                  >
                    <button onClick={logout}>
                      <LogOut />
                      {t("common.signOut")}
                    </button>
                  </Record>
                  <div className="pt-preference">
                    <strong>{t("portal.appearance")}</strong>
                    <div className="controls">
                      <LanguageSelector />
                      <ThemeSelector />
                    </div>
                  </div>
                  {me.team && <Organizations ctx={ctx} />}
                </>
              )}
              {page === SettingsPage.Organizations && (
                <Organizations ctx={ctx} />
              )}
              {page === SettingsPage.Preferences && (
                <>
                  {checkbox("resetView", t("portal.alwaysOpenTheResourceList"))}
                  {checkbox("offline", t("portal.keepOffline"))}
                  <button
                    onClick={() => {
                      preferences({ offline: false });
                      ctx.status(t("common.saved"));
                    }}
                  >
                    {t("portal.clearOfflineData")}
                  </button>
                </>
              )}
              {page === SettingsPage.Notifications && (
                <NotificationSettings ctx={ctx} run={run} busy={busy} />
              )}
              {page === SettingsPage.Sessions &&
                rows?.map((row) => (
                  <Record
                    key={row.id}
                    icon={Monitor}
                    title={row.name || actorName(row.user)}
                    meta={
                      t("common.lastUsed") +
                      " · " +
                      date(row.last_used || row.created) +
                      " · " +
                      t("common.expires") +
                      " " +
                      date(row.expires)
                    }
                  >
                    <button
                      disabled={busy}
                      onClick={() =>
                        run(() => api("/sessions", { id: row.id }))
                      }
                    >
                      <Trash2 />
                      {t("common.revoke")}
                    </button>
                  </Record>
                ))}
              {page === SettingsPage.Backups && (
                <>
                  <button
                    disabled={busy || !!error?.reauth}
                    onClick={() => run(() => api("/backups", {}))}
                  >
                    <Plus />
                    {t("portal.createBackup")}
                  </button>
                  {rows?.map((row) => (
                    <Record
                      key={row.id}
                      icon={Archive}
                      title={date(row.created)}
                      meta={Math.ceil(row.size / 1024) + " KB"}
                    >
                      <button
                        disabled={busy}
                        onClick={() =>
                          run(async () =>
                            download(
                              await api(
                                "/backups/" + encodeURIComponent(row.id),
                                undefined,
                                { binary: true },
                              ),
                              row.id,
                            ),
                          )
                        }
                      >
                        <ArrowDownToLine />
                        {t("portal.download")}
                      </button>
                    </Record>
                  ))}
                </>
              )}
              {page === SettingsPage.System && rows && (
                <SystemInfo data={rows} />
              )}
              {page === SettingsPage.Audit && rows && (
                <Audit rows={rows} entries={entries} />
              )}
              {!error &&
                rows?.length === 0 &&
                [SettingsPage.Sessions, SettingsPage.Backups].includes(
                  page,
                ) && <EmptyState>{t("common.noEntries")}</EmptyState>}
              {page === SettingsPage.General && <PortalConfig ctx={ctx} />}
            </>
          )}
        </section>
      </div>
    </main>
  );
}
