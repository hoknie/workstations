import { locale, t } from "#i18n";

import { AdminAction, PermissionAction } from "#model/accessTypes";
import { JobStatus, Op } from "#model/operations";
import {
  AuditEvent,
  AuditOutcome,
  Availability,
  PortalPage,
  SettingsPage,
} from "#model/portalTypes";
import { Health } from "#model/resources";
import { active, filters } from "#model/status";

export function date(value) {
  if (!value) return t("state.unknown");
  const time = new Date(typeof value === "number" ? value * 1000 : value);
  return Number.isNaN(time.valueOf())
    ? t("state.unknown")
    : time.toLocaleString(locale);
}
export const pathFor = (id, page = PortalPage.Resources, resource = "") =>
  "/w/" +
  encodeURIComponent(id) +
  "/" +
  page +
  (resource ? "/" + encodeURIComponent(resource) : "");
export function routeParts(path) {
  try {
    return path.split("/").slice(1).map(decodeURIComponent);
  } catch {
    return ["missing"];
  }
}
export function describeWorkspace(entry, snapshot, operations) {
  const data = snapshot?.data;
  const services = data?.services ?? [];
  const running = services.filter(active).length;
  return {
    ...entry,
    data,
    services,
    running,
    stopped: services.filter(filters.Stopped).length,
    problems: services.filter(filters.Problems).length,
    updated: snapshot?.updated,
    offline: !!snapshot?.offline,
    operation: operations.find(
      (o) =>
        o.workspace === entry.id &&
        [
          JobStatus.Running,
          JobStatus.Pending,
          JobStatus.AwaitingApproval,
          JobStatus.Reconnecting,
        ].includes(o.status),
    ),
  };
}
export function searchable(entry) {
  return [
    entry.name,
    entry.owner,
    entry.description,
    entry.environment,
    entry.platform,
    entry.organization,
    ...(entry.capabilities ?? []),
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
}
export function actorName(id) {
  return id === "local" ? t("common.local") : id?.replace(/^oidc:[^:]+:/, "");
}

export function notificationText(item, entries) {
  const name = entries.find((e) => e.id === item.workspace)?.name;
  const prefix = item.workspace + ": ";
  const message = item.message?.startsWith(prefix)
    ? actionName(item.message.slice(prefix.length))
    : item.message;
  return { title: name || item.title, message };
}

export function auditOutcomeLabel(row) {
  if (row.action === AuditEvent.ConfigWrite) {
    const revisions = /^([a-f0-9]{64}) -> ([a-f0-9]{64})$/i.exec(row.outcome);
    if (revisions)
      return revisions[1].slice(0, 9) + " → " + revisions[2].slice(0, 9);
  }
  return actionName(row.outcome.split("/")[0]);
}

export function actionName(status) {
  const labels = {
    [Availability.Online]: "state.online",
    [Availability.Offline]: "state.offline",
    [Health.Unhealthy]: "state.unhealthy",
    [AuditEvent.ConfigWrite]: "portal.editConfiguration",
    [AuditEvent.Login]: "portal.signedIn",
    [AuditEvent.Logout]: "portal.signedOut",
    [AuditOutcome.Accepted]: "portal.accepted",
    [AuditOutcome.Requested]: "portal.requested",
    [AuditOutcome.Denied]: "portal.denied",
    [AuditOutcome.Rejected]: "portal.rejected",
    [AdminAction.Save]: "common.save",
    [AdminAction.Remove]: "common.remove",
    [AdminAction.Rotate]: "portal.rotate",
    [AuditEvent.Pair]: "portal.pairDevice",
    [AuditEvent.AgentConnect]: "portal.connectTeam",
    [AuditEvent.AgentDisconnect]: "portal.disconnectTeam",
    [AuditEvent.SaveWorkspace]: "portal.saveWorkspace",
    [AuditEvent.RemoveWorkspace]: "portal.removeWorkspace",
    [JobStatus.AwaitingApproval]: "portal.awaitingApproval",
    [JobStatus.Pending]: "state.pending",
    [JobStatus.Running]: "state.running",
    [JobStatus.Cancelled]: "state.cancelled",
    [JobStatus.Reconnecting]: "common.reconnecting",
    [JobStatus.Unknown]: "state.unknown",
    [JobStatus.Failed]: "state.failed",
    [JobStatus.Succeeded]: "portal.succeeded",
    [PermissionAction.Start]: "common.start",
    [PermissionAction.Stop]: "common.stop",
    [PermissionAction.Restart]: "common.restart",
    [PermissionAction.Switch]: "common.switchProfile",
    [PermissionAction.ForceStop]: "operations.forceStop",
    [PermissionAction.Bind]: "common.manualBinding",
    [PermissionAction.Profile]: "common.profile",
    [PermissionAction.Logs]: "common.logs",
    [Op.Action]: "portal.action",
    [PermissionAction.View]: "portal.viewResources",
    [PermissionAction.Download]: "portal.download",
    [PermissionAction.NamedActions]: "portal.allNamedActions",
    [PermissionAction.Placement]: "resources.environments",
    [PermissionAction.Runtime]: "resources.runtime",
    [PermissionAction.Variables]: "resources.launchVariables",
    [PermissionAction.Reveal]: "common.revealMaskedValues",
    [PermissionAction.History]: "portal.activity",
    [PermissionAction.Output]: "logs.output",
    [PermissionAction.Cancel]: "common.cancel",
    [PermissionAction.Approve]: "portal.approve",
    [PermissionAction.Audit]: "portal.auditLog",
    [PermissionAction.Config]: "portal.configuration",
    [PermissionAction.ConfigEdit]: "portal.editConfiguration",
    [PermissionAction.Inventory]: "portal.servers",
    [PermissionAction.Backup]: "portal.backups",
    [PermissionAction.Admin]: "portal.administration",
    [PermissionAction.Users]: "portal.users",
    [PermissionAction.Roles]: "portal.roles",
    [PermissionAction.Tokens]: "portal.apiTokens",
    [PermissionAction.Settings]: "portal.settings",
    [PermissionAction.Book]: "portal.reserveServer",
    [PermissionAction.Extend]: "portal.extendReservation",
    [PermissionAction.Release]: "portal.releaseServer",
    [PermissionAction.Override]: "portal.overrideReservation",
  };
  return t(Object.hasOwn(labels, status) ? labels[status] : status);
}
export function offlineCopy(data) {
  // Explicit projection. Do not copy arbitrary snapshot fields, endpoints or secrets.
  return {
    workspace: data.workspace,
    profile: data.profile,
    services: data.services.map(
      ({ name, title, state, health, kind, dependencies }) => ({
        name,
        title,
        state,
        health,
        kind,
        dependencies,
      }),
    ),
  };
}
export function readSaved(key, fallback, storage = "localStorage") {
  try {
    return JSON.parse(window[storage].getItem(key)) ?? fallback;
  } catch {
    return fallback;
  }
}
export function save(key, value, storage = "localStorage") {
  try {
    if (value == null) window[storage].removeItem(key);
    else window[storage].setItem(key, JSON.stringify(value));
  } catch {
    /* storage may be disabled */
  }
}
export function portalKey(me, key) {
  return "portal." + JSON.stringify([me.organization || "", me.id, key]);
}
export const openStatuses = [
  JobStatus.AwaitingApproval,
  JobStatus.Pending,
  JobStatus.Running,
  JobStatus.Reconnecting,
];
export function isApiEntry(entry) {
  return !!(entry.organization_id || entry.organization);
}
export function sectionTitle(section) {
  const labels = {
    [PortalPage.Issues]: "portal.attentionNeeded",
    [PortalPage.Overview]: "common.overview",
    [PortalPage.Activity]: "portal.activity",
    [PortalPage.Favorites]: "portal.favorites",
    [PortalPage.Workspaces]: "common.workspaces",
    [PortalPage.Servers]: "portal.servers",
    [PortalPage.Settings]: "portal.settings",
    [PortalPage.Administration]: "portal.administration",
    [SettingsPage.About]: "portal.about",
    [SettingsPage.Audit]: "portal.auditLog",
    [SettingsPage.Roles]: "portal.roles",
    [SettingsPage.Tokens]: "portal.apiTokens",
    [SettingsPage.Users]: "portal.users",
    [SettingsPage.Groups]: "common.groups",
    [SettingsPage.Invitations]: "portal.invitations",
    [SettingsPage.Sessions]: "portal.sessions",
    [SettingsPage.Organizations]: "portal.organizationConnections",
    [SettingsPage.System]: "portal.systemInformation",
    [SettingsPage.Backups]: "portal.backups",
    [SettingsPage.Config]: "portal.configuration",
    [SettingsPage.General]: "portal.general",
    [SettingsPage.Notifications]: "portal.notifications",
    [SettingsPage.Profile]: "common.profile",
    [SettingsPage.Appearance]: "portal.appearance",
    [SettingsPage.Permissions]: "portal.permissions",
    [SettingsPage.Authentication]: "portal.authentication",
    [SettingsPage.Preferences]: "portal.preferences",
  };
  return Object.hasOwn(labels, section)
    ? t(labels[section])
    : t("common.overview");
}

export function cacheLifetime(me, entry) {
  if (entry.organization_id)
    return entry.organization_user ? (entry.cache_ttl ?? 0) : 0;
  return me.team ? (me.cache_ttl ?? 0) : 86400;
}
const indexKey = "portal.offlineIndex";
export function offlineIndex() {
  const index = readSaved(indexKey, null, "sessionStorage");
  return Array.isArray(index) ? index : null;
}
export function rememberOffline(index) {
  save(indexKey, index, "sessionStorage");
}
const personalIndex = "portal.personalSummaries";
export function syncOffline(entries, enabled, cacheKey, lifetime, personal) {
  const index = enabled
    ? entries
        .filter((e) => lifetime(e) > 0)
        .map((e) => ({ key: cacheKey(e), ttl: lifetime(e) }))
    : null;
  clearOffline(new Set(index?.map((e) => e.key)));
  rememberOffline(index);
  save(personalIndex, personal ? index : null);
}
export function offlineEntries(personal = false) {
  const index = personal
    ? readSaved(personalIndex, offlineIndex())
    : offlineIndex();
  if (!Array.isArray(index)) return [];
  return index.flatMap(({ key, ttl }) => {
    const item = readSaved(key, null);
    if (!Array.isArray(item?.data?.services)) return [];
    const expires = (item.updated + ttl) * 1000;
    return expires > Date.now() ? [{ ...item, key, expires }] : [];
  });
}
export function clearOffline(keep) {
  if (!keep) {
    rememberOffline(null);
    save(personalIndex, null);
  }
  try {
    for (const key of Object.keys(window.localStorage)) {
      if (key.startsWith("portal.[") && !keep?.has(key)) {
        const fields = JSON.parse(key.slice("portal.".length));
        if (fields[2]?.[0] === Availability.Offline)
          window.localStorage.removeItem(key);
      }
    }
  } catch {
    /* optional browser storage */
  }
}
