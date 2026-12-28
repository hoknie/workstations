export const TicketKind = Object.freeze({
  Join: "join",
  Device: "device",
});

export const PortalPage = Object.freeze({
  Overview: "overview",
  Issues: "issues",
  Workspaces: "workspaces",
  Favorites: "favorites",
  Activity: "activity",
  Servers: "servers",
  Administration: "administration",
  Settings: "settings",
  Workspace: "w",
  Organization: "org",
  Resources: "resources",
  Admin: "admin",
  Notifications: "notifications",
  Organizations: "organizations",
  Login: "login",
  Setup: "setup",
  System: "system",
});

export const SettingsPage = Object.freeze({
  About: "about",
  Organizations: "organizations",
  Profile: "profile",
  Sessions: "sessions",
  System: "system",
  Backups: "backups",
  Config: "config",
  General: "general",
  Notifications: "notifications",
  Appearance: "appearance",
  Permissions: "permissions",
  Authentication: "authentication",
  Preferences: "preferences",
  Audit: "audit",
  Users: "users",
  Roles: "roles",
  Groups: "groups",
  Invitations: "invitations",
  Tokens: "tokens",
});

export const DrawerKind = Object.freeze({
  Edit: "edit",
  Remove: "remove",
  Notifications: "notifications",
  Palette: "palette",
  Bulk: "bulk",
  Config: "config",
  Options: "options",
  Agent: "agent",
});

export const ConnectionKind = Object.freeze({
  Edit: "edit",
  Local: "local",
  Remote: "remote",
  Reverse: "reverse",
});

export const Risk = Object.freeze({
  Low: "low",
  Medium: "medium",
  High: "high",
});

export const DirectoryView = Object.freeze({
  List: "list",
  Cards: "cards",
});

export const Grouping = Object.freeze({
  Organization: "organization",
  Environment: "environment",
});

export const SortOrder = Object.freeze({
  Name: "name",
  Time: "time",
  Issues: "issues",
});

export const Availability = Object.freeze({
  Offline: "offline",
  Online: "online",
  Problems: "problems",
});

export const NotificationFilter = Object.freeze({
  All: "all",
  Unread: "unread",
  Errors: "errors",
});

export const AuditFormat = Object.freeze({
  Csv: "csv",
  Json: "json",
});

export const AuditOutcome = Object.freeze({
  Accepted: "accepted",
  Pending: "pending",
  Issued: "issued",
  Requested: "requested",
  Denied: "denied",
  Rejected: "rejected",
  Succeeded: "succeeded",
  Failed: "failed",
});

export const AuditEvent = Object.freeze({
  Login: "login",
  Logout: "logout",
  Pair: "pair",
  Revoke: "revoke",
  Backup: "backup",
  Bootstrap: "bootstrap",
  EnrollmentIssue: "enrollment.issue",
  EnrollmentRevoke: "enrollment.revoke",
  ConfigWrite: "config.write",
  Admin: "admin",
  Operation: "operation",
  Reconcile: "reconcile",
  AgentConnect: "agent.connect",
  AgentDisconnect: "agent.disconnect",
  SaveWorkspace: "workspace.save",
  RemoveWorkspace: "workspace.remove",
});

export const IdentityField = Object.freeze({
  Issuer: "issuer",
  ClientId: "client_id",
  ClientSecret: "client_secret",
  GroupsClaim: "groups_claim",
  Scope: "scope",
});

export const SystemMetric = Object.freeze({
  Workspaces: "workspaces",
  Subscriptions: "subscriptions",
  Uptime: "uptime",
  Operations: "operations",
  Running: "running",
  Queued: "queued",
  Database: "database",
  Protocol: "protocol",
  Version: "version",
});

export const AuditTarget = Object.freeze({
  Oidc: "oidc",
  Session: "session",
});

export const PortalErrorCode = Object.freeze({
  ReauthRequired: "reauth_required",
});
