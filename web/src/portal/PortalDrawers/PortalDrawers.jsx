import React, { useState } from "react";
import {
  CheckCheck,
  Clipboard,
  ExternalLink,
  FolderOpen,
  Link2,
  PenLine,
  RefreshCw,
  Star,
  Trash2,
} from "lucide-react";

import { PortalConfig } from "#portal/PortalConfig";
import { WorkspaceAgent } from "#portal/WorkspaceAgent";
import { WorkspaceForm } from "#portal/WorkspaceForm";

import { ActionMenu } from "#ui/ActionMenu";
import { ConfirmationDialog } from "#ui/ConfirmationDialog";
import { Drawer } from "#ui/Drawer";
import { EmptyState } from "#ui/EmptyState";
import { SearchField } from "#ui/SearchField";
import { Select } from "#ui/Select";

import { copyText } from "#hooks/useClipboard";

import { t } from "#i18n";

import { BulkStrategy } from "#model/operations";
import {
  actionName,
  date,
  notificationText,
  pathFor,
  searchable,
} from "#model/portal";
import { ConnectionKind, DrawerKind, PortalPage } from "#model/portalTypes";

export function PortalDrawers({ drawer, ctx }) {
  const { type, entry, targets = [], action } = drawer;
  const { entries, route, show, me, prefs, notifications, api, refresh } = ctx;
  const [query, search] = useState("");
  const [strategy, choose] = useState(BulkStrategy.Continue);
  const [message, fail] = useState("");
  const [busy, wait] = useState(false);
  const close = () => show(null);
  const term = query.toLowerCase().trim();
  const go = (path) => {
    close();
    route.go(path);
  };
  const resourceHits = entries
    .flatMap((e) =>
      e.services
        .filter((s) => [s.name, s.title].join(" ").toLowerCase().includes(term))
        .slice(0, 10)
        .map((s) => ({ entry: e, s })),
    )
    .slice(0, 25);
  async function send(fn, { dismiss = true } = {}) {
    fail("");
    wait(true);
    try {
      await fn();
      refresh();
      if (dismiss) close();
    } catch (e) {
      fail(e.message);
    } finally {
      wait(false);
    }
  }
  if (type === DrawerKind.Palette)
    return (
      <Drawer centered title={t("common.search")} close={close}>
        <SearchField
          autoFocus

          value={query}
          onChange={(e) => search(e.target.value)}
          placeholder={t("portal.searchWorkspacesAndResources")}
        />
        <h3>{t("common.workspaces")}</h3>
        {entries
          .filter((e) => searchable(e).includes(term))
          .slice(0, 20)
          .map((e) => (
            <button key={e.id} className="link" onClick={() => ctx.open(e.id)}>
              {e.name}
              <small>
                {e.organization || me.organization || t("common.personal")}
              </small>
            </button>
          ))}
        {term && resourceHits.length > 0 && (
          <>
            <h3>{t("common.resources")}</h3>
            {resourceHits.map(({ entry, s }) => (
              <button
                className="link"
                key={JSON.stringify([entry.id, s.name])}
                onClick={() =>
                  go(pathFor(entry.id, PortalPage.Resources, s.name))
                }
              >
                {s.title || s.name}
                <small>{entry.name}</small>
              </button>
            ))}
          </>
        )}
        <h3>{t("common.actions")}</h3>
        {me.admin && (
          <button
            className="link"
            onClick={() => show({ type: DrawerKind.Edit })}
          >
            {t("portal.addWorkspace")}
          </button>
        )}
        <button
          className="link"
          onClick={() => {
            refresh();
            close();
          }}
        >
          {t("common.refresh")}
        </button>
      </Drawer>
    );
  if (type === DrawerKind.Notifications)
    return (
      <Drawer title={t("portal.notifications")} close={close}>
        {notifications.length === 0 && (
          <EmptyState>{t("portal.noNotifications")}</EmptyState>
        )}
        {notifications.length > 0 && (
          <button
            className="pt-read-all"
            disabled={busy || !notifications.some((n) => !n.read)}
            onClick={() =>
              send(() => api("/notifications/read-all", {}), { dismiss: false })
            }
          >
            <CheckCheck />
            {t("portal.markAllAsRead")}
          </button>
        )}
        {message && <p role="alert">{message}</p>}
        {notifications.map((n) => {
          const text = notificationText(n, entries);
          return (
            <button
              key={n.id}
              disabled={busy}
              className="pt-notice"
              onClick={() =>
                send(async () => {
                  await api("/notifications/" + encodeURIComponent(n.id), {});
                  if (n.workspace) go(pathFor(n.workspace));
                })
              }
            >
              <b>
                {!n.read && <i />}
                {text.title}
              </b>
              {text.message}
              <small>{date(n.created)}</small>
            </button>
          );
        })}
      </Drawer>
    );
  if (type === DrawerKind.Config)
    return (
      <Drawer wide title={entry.name} close={close}>
        <PortalConfig ctx={ctx} workspace={entry.id} />
      </Drawer>
    );
  if (type === DrawerKind.Agent)
    return <WorkspaceAgent ctx={ctx} drawer={drawer} close={close} />;
  if (type === DrawerKind.Edit)
    return (
      <Drawer
        centered
        title={entry ? t("portal.editWorkspace") : t("portal.addWorkspace")}
        close={close}
      >
        <WorkspaceForm ctx={ctx} entry={entry} />
      </Drawer>
    );
  if (type === DrawerKind.Options) {
    const path = pathFor(entry.id);
    return (
      <ActionMenu anchor={drawer.anchor} label={entry.name} close={close}>
        <button onClick={() => ctx.open(entry.id)}>
          <FolderOpen />
          {t("portal.open")}
        </button>
        <button
          onClick={() => {
            // A same-origin child inherits the tab session without putting credentials in a URL.
            const child = window.open(path);
            if (child) child.opener = null;
            else ctx.open(entry.id);
            close();
          }}
        >
          <ExternalLink />
          {t("portal.openInNewTab")}
        </button>
        <button
          onClick={() => {
            ctx.favorite(entry.id);
            close();
          }}
        >
          <Star />
          {prefs.favorites?.includes(entry.id)
            ? t("portal.removeFromFavorites")
            : t("portal.addToFavorites")}
        </button>
        <button
          onClick={() => {
            refresh();
            close();
          }}
        >
          <RefreshCw />
          {t("common.refresh")}
        </button>
        <button
          onClick={() =>
            send(async () => {
              await copyText(location.origin + path);
              ctx.status(t("common.copied"));
            })
          }
        >
          <Clipboard />
          {t("portal.copyLink")}
        </button>
        {me.admin && !entry.organization_id && (
          <>
            {" "}
            <hr />
            {!me.team &&
              (entry.kind === ConnectionKind.Local || entry.agent) && (
                <button onClick={() => show({ type: DrawerKind.Agent, entry })}>
                  <Link2 />
                  {entry.agent
                    ? t("portal.teamConnection")
                    : t("portal.connectTeam")}
                </button>
              )}
            <button onClick={() => show({ type: DrawerKind.Edit, entry })}>
              <PenLine />
              {t("common.edit")}
            </button>
            <button
              className="danger"
              onClick={() => show({ type: DrawerKind.Remove, entry })}
            >
              <Trash2 />
              {t("portal.removeFromPortal")}
            </button>
          </>
        )}
        {message && <p role="alert">{message}</p>}
      </ActionMenu>
    );
  }
  const bulk = type === DrawerKind.Bulk;
  const confirmation = bulk ? "BULK" : entry.name;
  return (
    <ConfirmationDialog
      requiredName={confirmation}
      busy={busy}
      confirm={(value) =>
        send(() =>
          bulk
            ? api("/operations/bulk", {
                action,
                workspaces: targets.map((r) => r.id),
                confirm: value,
                strategy,
              })
            : api(
                (entry.reverse ? "/enrollments/" : "/workspaces/") +
                  encodeURIComponent(entry.id),
                undefined,
                { method: "DELETE" },
              ),
        )
      }
      title={bulk ? actionName(action) : t("portal.removeFromPortal")}
      close={close}
    >
      {bulk ? (
        <>
          {targets.map((row) => (
            <div className="uiStack" key={row.id}>
              <strong>
                {row.name} · {row.environment || t("common.default")}
              </strong>
              <small>
                {row.services.map((s) => s.title || s.name).join(", ")}
              </small>
            </div>
          ))}
          <Select value={strategy} onChange={(e) => choose(e.target.value)}>
            <option value={BulkStrategy.Continue}>
              {t("portal.continueIndependentOperations")}
            </option>
            <option value={BulkStrategy.Stop}>
              {t("portal.stopAtFirstError")}
            </option>
          </Select>
        </>
      ) : (
        <p>{t("portal.removeHint")}</p>
      )}
      {message && <p role="alert">{message}</p>}
    </ConfirmationDialog>
  );
}
