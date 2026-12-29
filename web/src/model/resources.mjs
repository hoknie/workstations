export const ResourceState = Object.freeze({
  Running: "running",
  Stopped: "stopped",
  Paused: "paused",
  Restarting: "restarting",
  Created: "created",
  Exited: "exited",
  Absent: "absent",
  Manual: "manual",
  Unknown: "unknown",
  Unreported: "unreported",
  Preview: "preview",
  Dead: "dead",
  Removing: "removing",
  Remote: "remote",
});

export const Health = Object.freeze({
  Healthy: "healthy",
  Unhealthy: "unhealthy",
  Starting: "starting",
});

export const Readiness = Object.freeze({
  Started: "started",
  Completed: "completed",
  Healthy: "healthy",
  Available: "available",
});

export const Control = Object.freeze({
  Local: "local",
  Compose: "compose",
  Command: "command",
  Api: "api",
});

export const ResourceKind = Object.freeze({
  App: "app",
  Docker: "docker",
});

export const ResourceGroup = Object.freeze({
  Services: "services",
  Infrastructure: "infrastructure",
});

export const ScopeType = Object.freeze({
  Local: "local",
  Sandbox: "sandbox",
  Dynamic: "dynamic",
  Workstation: "workstation",
});

export const BindingField = Object.freeze({
  Scope: "scope",
  Control: "control",
});

export const ResourceFilter = Object.freeze({
  All: "All",
  Running: "Running",
  Stopped: "Stopped",
  Problems: "Problems",
});

export const ActionScope = Object.freeze({
  Group: "group",
  Stack: "stack",
  Selection: "selection",
});

export const FilterEvent = Object.freeze({
  Restore: "restore",
  ResetShared: "resetShared",
  Reset: "reset",
  Pick: "pick",
  Category: "category",
  Scope: "scope",
  Filter: "filter",
  Query: "query",
  Menu: "menu",
  Checked: "checked",
  Toggle: "toggle",
});

export const RuntimeField = Object.freeze({
  Networks: "networks",
  Volumes: "volumes",
  Ports: "ports",
  Status: "status",
});
