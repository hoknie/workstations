export const Op = Object.freeze({
  Start: "start",
  Stop: "stop",
  Restart: "restart",
  Up: "up",
  Down: "down",
  UpOnly: "up_only",
  RestartOnly: "restart_only",
  ForceStop: "force_stop",
  Logs: "logs",
  Action: "action",
  Status: "status",
  Profile: "profile",
  Switch: "switch",
  Placement: "placement",
  Bind: "bind",
  Variables: "variables",
  Runtime: "runtime",
  Inspect: "inspect",
  Observe: "observe",
  Layout: "layout",
  InspectLayout: "inspect_layout",
  Admin: "admin",
  Portal: "portal",
  Describe: "describe",
  Exec: "exec",
  Activity: "activity",
  Unwatch: "unwatch",
  Cancel: "cancel",
});

export const SocketEvent = Object.freeze({
  Ready: "ready",
  BindingsChanged: "bindings_changed",
  AdminChanged: "admin_changed",
  Started: "started",
  Finished: "finished",
  Progress: "progress",
  Result: "result",
  Status: "status",
  Logs: "logs",
  Disconnected: "disconnected",
});

export const WaitKind = Object.freeze({
  Dependencies: "dependencies",
  Consumers: "consumers",
  Slot: "slot",
  Blocked: "blocked",
});

export const JobStage = Object.freeze({
  Log: "log",
  Hook: "hook",
  Launch: "launch",
  Waiting: "waiting",
  Queued: "queued",
  Starting: "starting",
  Running: "running",
  Done: "done",
  Failed: "failed",
  Stopping: "stopping",
  Stopped: "stopped",
  Cancelled: "cancelled",
  Preparing: "preparing",
  Skipped: "skipped",
});

export const JobStatus = Object.freeze({
  Pending: "pending",
  AwaitingApproval: "awaiting_approval",
  Running: "running",
  Reconnecting: "reconnecting",
  Succeeded: "succeeded",
  Failed: "failed",
  Cancelled: "cancelled",
  Unknown: "unknown",
});

export const ServerAction = Object.freeze({
  Status: "status",
  Generate: "generate",
  Revoke: "revoke",
  Issue: "issue",
  Reset: "reset",
  Enable: "enable",
  Disable: "disable",
});

export const BulkStrategy = Object.freeze({
  Continue: "continue",
  Stop: "stop",
});

export const PortalTask = Object.freeze({
  Register: "register",
});
