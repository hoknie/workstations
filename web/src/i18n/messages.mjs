import { states } from "./states.mjs";

// Stable wire codes map to dashboard catalog keys independently of CLI wording.
export const messages = {
  oversized_line: "[Oversized line skipped]",
  execution_failed: "Execution failed",
  access_denied: "Access denied",
  reopen_link: "Reopen the link from the terminal",
  invalid_request: "Invalid request",
  too_many_requests: "Too many requests",
  missing_id: "missing id",
  invalid_id: "invalid id",
  workstation_busy: "Workstation is busy",
  workspace_locked: "workstation busy",
  no_active_operation: "No active operation",
  operation_finished: "Operation already finished",
  shutdown_not_cancellable: "Shutdown cannot be cancelled",
  operation_cancelled: "Operation cancelled",
  preview_read_only: "preview is read-only",
  preview_publication: "preview cannot publish resources",
  profile_changed: "Profile changed. Refresh the page",
  profile_selected: "Profile already selected",
  stack_stop_failed: "Failed to stop the current stack",
  stack_start_failed: "Failed to start the new stack",
  unexpected_resources: "unexpected resource list",
  expected_resource: "expected one resource",
  unknown_action: "unknown action",
  invalid_binding: "expected a binding only for bind",
  invalid_task: "expected a task id only for action",
  action_required: "action id required",
  action_forbidden: "unknown or forbidden action",
  no_eligible_resources: "no eligible resources",
  missing_destination: "missing destination",
  invalid_destination: "invalid destination",
  unsupported_read: "unsupported read",
  invalid_switch: "invalid switch request",
  invalid_admin_request: "invalid admin request",
  missing_admin_task: "missing admin task",
  unsupported_operation: "unsupported operation",
  admin_preview: "Server management is unavailable in the example",
  external_key: "WS_PEER_KEY sets the key",
  unknown_server_action: "Unknown server action",
  tls_invalid: "invalid server.tls certificate or key",
  tls_required: "network access requires TLS",
  missing_home: "missing HOME",
  invalid_workspace_state: "invalid workspace state",
  invalid_server_settings: "invalid server settings",
  invalid_selection: "invalid selection state",
  invalid_ssh_host: "invalid SSH host",
  invalid_ssh_workspace: "invalid ssh workspace",
  invalid_access_key: "missing or invalid access key",
  https_required: "expected HTTPS scope URL",
  peer_ca_missing: "peer CA file not found",
  peer_unavailable: "peer snapshot unavailable",
  instance_mismatch: "instance mismatch",
  provided_variable_missing: "provided variable is missing",
  expansion_too_large: "expansion too large",
  cyclic_substitution: "cyclic or excessively deep substitution",
  ssh_local_unsupported: "SSH local processes unsupported",
  process_exited: "process exited during startup",
  process_inspection_failed: "cannot inspect process identity with ps",
  empty_pid: "empty PID record",
  missing_tcp_port: "missing tcp port",
  startup_cancelled: "Startup cancelled",
  process_stopped: "process stopped, check logs",
  port_conflict:
    "health check already passes without a managed process, check for a port conflict",
  remote_dependency_unavailable: "remote dependency unavailable",
  remote_endpoint_missing: "missing remote endpoint",
  control_required: "choose a control",
  file_not_found: "No such file or directory",
  permission_denied: "Permission denied",
  address_in_use: "Address already in use",
  connection_refused: "Connection refused",
  timeout: "Operation timed out",
  temporarily_unavailable: "Resource temporarily unavailable",
  missing_variable: "missing variable {variable}",
  missing_workspace: "missing workspace {path}",
  invalid_dotenv: "invalid dotenv {path}",
  unknown_resource: "unknown resource {name}",
  unknown_scope: "unknown scope {scope}",
  unknown_profile: "unknown profile {profile}",
  unknown_control: "unknown control {control}",
  unknown_connection: "unknown connection {connection}",
  resource_in_use: "still needed by {consumer}",
  dependency_cycle: "dependency cycle at {name}",
  unresolved_dependency: "unresolved dependency {dependency}",
  ps_failed: "ps failed for PID {pid}",
  private_directory: "expected private directory {path}",
  snapshot_bind: "cannot bind snapshot API to {address}",
  remote_scope_unavailable: "remote scope {scope} unavailable",
  not_published: "{resource} not published by {scope}",
  dependency_unhealthy: "{resource} not healthy",
  dependency_unavailable: "{resource} unavailable",
  control_unavailable: "{method} unavailable for {scope}/{mode}",
  dependency_not_ready: "dependency not ready ({condition})",
  command_failed: "{command} failed ({reason})",
  command_signalled: "{command} failed ({reason})",
  outcome_started: "Started",
  outcome_stopped: "Stopped",
  outcome_optional_unavailable: "Optional dependency unavailable",
  outcome_optional_failed: "Optional dependency failed to start",
  operation_denied: "Access denied",
  cleanup_failed: "Failed to stop",
  queued: "Queued",
  checking_settings: "Checking settings",
  checking_dependencies: "Checking dependencies",
  remote_verified: "Remote resource verified",
  resource_available: "Resource available",
  optional_unavailable: "Optional dependency unavailable",
  optional_failed: "Optional dependency failed to start",
  running_action: "Running action",
  starting: "Starting",
  started: "Started",
  already_running: "already running",
  stopping: "Stopping",
  stopped: "Stopped",
  command_completed: "Command completed",
  cancelling_startup: "Cancelling startup",
  starting_compose: "Starting Docker Compose",
  starting_process: "Starting process",
  readiness_check: "Readiness check",
  before_start: "Preparing",
  after_start: "After startup",
  before_stop: "Before shutdown",
};

const denied = {
  start: "start denied",
  stop: "stop denied",
  restart: "restart denied",
  logs: "logs denied",
  exec: "exec denied",
};
const methods = { local: "Process", command: "Command", compose: "Compose" };

function render(code, p, t, locale) {
  if (!Object.hasOwn(messages, code)) return t("Execution failed");
  const key = messages[code];
  switch (code) {
    case "operation_denied":
      return t(Object.hasOwn(denied, p.operation) ? denied[p.operation] : key);
    case "cleanup_failed":
      return t(key) + " " + p.resources;
    case "command_failed":
    case "command_signalled":
      return t(key, {
        command: p.command,
        reason:
          code === "command_failed"
            ? t("exit status") + ": " + p.exit_code
            : t("signal") + ": " + p.signal,
      });
    case "control_unavailable":
      return t(key, {
        ...p,
        method: t(methods[p.method] ?? p.method),
        mode: t(p.mode),
      });
    case "dependency_not_ready":
      return t(key, {
        condition: p.condition === "healthy" ? t("Healthy") : t(p.condition),
      });
    case "before_start":
    case "after_start":
    case "before_stop":
      return t(key) + " - " + p.step + "/" + p.total;
    case "readiness_check": {
      const label = (value) =>
        locale !== "en" && Object.hasOwn(states, value)
          ? t(states[value])
          : value;
      return [
        t(key),
        p.attempt + "/" + p.total,
        "-",
        label(p.state),
        label(p.health),
      ]
        .filter(Boolean)
        .join(" ");
    }
    default:
      return t(key, p);
  }
}

export function formatMessage({ code, params = {}, cause }, t, locale) {
  const prefix = params.context ? params.context + ": " : "";
  const suffix = cause ? ": " + formatMessage(cause, t, locale) : "";
  return prefix + render(code, params, t, locale) + suffix;
}
