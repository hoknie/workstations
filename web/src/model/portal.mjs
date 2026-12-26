import { locale, t } from "#i18n";

import { active, filters } from "#model/status";

export function date(value) {
  if (!value) return t("state.unknown");
  const time = new Date(typeof value === "number" ? value * 1000 : value);
  return Number.isNaN(time.valueOf())
    ? t("state.unknown")
    : time.toLocaleString(locale);
}
export const pathFor = (id, page = "resources", resource = "") =>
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
        ["running", "pending", "awaiting_approval", "reconnecting"].includes(
          o.status,
        ),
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

export function actionName(status) {
  const labels = {
    login: "portal.signedIn",
    logout: "portal.signedOut",
    accepted: "portal.accepted",
    requested: "portal.requested",
    denied: "portal.denied",
    rejected: "portal.rejected",
    save: "common.save",
    remove: "common.remove",
    rotate: "portal.rotate",
    pair: "portal.pairDevice",
    "workspace.save": "portal.saveWorkspace",
    "workspace.remove": "portal.removeWorkspace",
    awaiting_approval: "portal.awaitingApproval",
    pending: "state.pending",
    running: "state.running",
    cancelled: "state.cancelled",
    reconnecting: "common.reconnecting",
    unknown: "state.unknown",
    failed: "state.failed",
    succeeded: "portal.succeeded",
    start: "common.start",
    stop: "common.stop",
    restart: "common.restart",
    switch: "common.switchProfile",
    force_stop: "operations.forceStop",
    bind: "common.manualBinding",
    profile: "common.profile",
    logs: "common.logs",
    action: "portal.action",
    view: "portal.viewResources",
    download: "portal.download",
    "action:*": "portal.allNamedActions",
    placement: "resources.environments",
    runtime: "resources.runtime",
    variables: "resources.launchVariables",
    reveal: "common.revealMaskedValues",
    history: "portal.activity",
    output: "logs.output",
    cancel: "common.cancel",
    approve: "portal.approve",
    audit: "portal.auditLog",
    config: "portal.configuration",
    config_edit: "portal.editConfiguration",
    inventory: "portal.servers",
    backup: "portal.backups",
    admin: "portal.administration",
    users: "portal.users",
    roles: "portal.roles",
    tokens: "portal.apiTokens",
    settings: "portal.settings",
    book: "portal.reserveServer",
    extend: "portal.extendReservation",
    release: "portal.releaseServer",
    override: "portal.overrideReservation",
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
  "awaiting_approval",
  "pending",
  "running",
  "reconnecting",
];
export function isApiEntry(entry) {
  return !!(entry.organization_id || entry.organization);
}
export function sectionTitle(section) {
  const labels = {
    overview: "common.overview",
    activity: "portal.activity",
    favorites: "portal.favorites",
    workspaces: "common.workspaces",
    servers: "portal.servers",
    settings: "portal.settings",
    administration: "portal.administration",
    audit: "portal.auditLog",
    roles: "portal.roles",
    tokens: "portal.apiTokens",
    users: "portal.users",
    groups: "common.groups",
    invitations: "portal.invitations",
    sessions: "portal.sessions",
    organizations: "portal.organizations",
    system: "portal.systemInformation",
    backups: "portal.backups",
    config: "portal.configuration",
    general: "portal.general",
    notifications: "portal.notifications",
    profile: "common.profile",
    appearance: "portal.appearance",
    permissions: "portal.permissions",
    authentication: "portal.authentication",
    preferences: "portal.preferences",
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
export function clearOffline(keep = new Set()) {
  try {
    for (const key of Object.keys(window.localStorage)) {
      if (key.startsWith("portal.[") && !keep.has(key)) {
        const fields = JSON.parse(key.slice("portal.".length));
        if (fields[2]?.[0] === "offline") window.localStorage.removeItem(key);
      }
    }
  } catch {
    /* optional browser storage */
  }
}
