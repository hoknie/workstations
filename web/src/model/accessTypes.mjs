export const AdminAction = Object.freeze({
  List: "list",
  Effective: "effective",
  Save: "save",
  Remove: "remove",
  Rotate: "rotate",
});

export const BuiltinRole = Object.freeze({
  Owner: "owner",
  Admin: "admin",
  Operator: "operator",
  Developer: "developer",
  Viewer: "viewer",
  Auditor: "auditor",
});

export const AccessSource = Object.freeze({
  Builtin: "builtin",
  Yaml: "yaml",
});

export const GrantKey = Object.freeze({
  Workspace: "workspace",
  Profile: "profile",
  Resource: "resource",
  Allow: "allow",
  Deny: "deny",
});

export const PermissionAction = Object.freeze({
  View: "view",
  Logs: "logs",
  Download: "download",
  Start: "start",
  Stop: "stop",
  Restart: "restart",
  ForceStop: "force_stop",
  NamedActions: "action:*",
  Placement: "placement",
  Profile: "profile",
  Switch: "switch",
  Bind: "bind",
  Runtime: "runtime",
  Variables: "variables",
  Reveal: "reveal",
  History: "history",
  Output: "output",
  Cancel: "cancel",
  Approve: "approve",
  Audit: "audit",
  Config: "config",
  ConfigEdit: "config_edit",
  Inventory: "inventory",
  Backup: "backup",
  Admin: "admin",
  Users: "users",
  Roles: "roles",
  Tokens: "tokens",
  Settings: "settings",
  Book: "book",
  Extend: "extend",
  Release: "release",
  Override: "override",
  All: "*",
});
