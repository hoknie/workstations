import { Language } from "#model/appearance";
import { Op } from "#model/operations";
import { Control, Readiness } from "#model/resources";

import { states } from "./states.mjs";

// Stable wire codes map to dashboard catalog keys independently of CLI wording.
export const messages = {
  oversized_line: "diagnostic.oversizedLine",
  execution_failed: "diagnostic.executionFailed",
  access_denied: "diagnostic.operationDenied",
  reopen_link: "diagnostic.reopenLink",
  invalid_request: "diagnostic.invalidRequest",
  too_many_requests: "diagnostic.tooManyRequests",
  missing_id: "diagnostic.missingId",
  invalid_id: "diagnostic.invalidId",
  workstation_busy: "diagnostic.workstationBusy",
  workspace_locked: "diagnostic.workspaceLocked",
  no_active_operation: "diagnostic.noActiveOperation",
  operation_finished: "diagnostic.operationFinished",
  shutdown_not_cancellable: "diagnostic.shutdownNotCancellable",
  operation_cancelled: "diagnostic.operationCancelled",
  preview_read_only: "diagnostic.previewReadOnly",
  preview_publication: "diagnostic.previewPublication",
  profile_changed: "diagnostic.profileChanged",
  profile_selected: "diagnostic.profileSelected",
  stack_stop_failed: "diagnostic.stackStopFailed",
  stack_start_failed: "diagnostic.stackStartFailed",
  unexpected_resources: "diagnostic.unexpectedResources",
  expected_resource: "diagnostic.expectedResource",
  unknown_action: "diagnostic.unknownAction",
  invalid_binding: "diagnostic.invalidBinding",
  invalid_task: "diagnostic.invalidTask",
  action_required: "diagnostic.actionRequired",
  action_forbidden: "diagnostic.actionForbidden",
  no_eligible_resources: "diagnostic.noEligibleResources",
  missing_destination: "diagnostic.missingDestination",
  invalid_destination: "diagnostic.invalidDestination",
  unsupported_read: "diagnostic.unsupportedRead",
  invalid_switch: "diagnostic.invalidSwitch",
  invalid_admin_request: "diagnostic.invalidAdminRequest",
  missing_admin_task: "diagnostic.missingAdminTask",
  unsupported_operation: "diagnostic.unsupportedOperation",
  admin_preview: "diagnostic.adminPreview",
  external_key: "diagnostic.externalKey",
  unknown_server_action: "diagnostic.unknownServerAction",
  tls_invalid: "diagnostic.tlsInvalid",
  tls_required: "diagnostic.tlsRequired",
  missing_home: "diagnostic.missingHome",
  invalid_workspace_state: "diagnostic.invalidWorkspaceState",
  invalid_server_settings: "diagnostic.invalidServerSettings",
  invalid_selection: "diagnostic.invalidSelection",
  invalid_ssh_host: "diagnostic.invalidSshHost",
  invalid_ssh_workspace: "diagnostic.invalidSshWorkspace",
  invalid_access_key: "diagnostic.invalidAccessKey",
  https_required: "diagnostic.httpsRequired",
  peer_ca_missing: "diagnostic.peerCaMissing",
  peer_unavailable: "diagnostic.peerUnavailable",
  instance_mismatch: "diagnostic.instanceMismatch",
  provided_variable_missing: "diagnostic.providedVariableMissing",
  expansion_too_large: "diagnostic.expansionTooLarge",
  cyclic_substitution: "diagnostic.cyclicSubstitution",
  ssh_local_unsupported: "diagnostic.sshLocalUnsupported",
  process_exited: "diagnostic.processExited",
  process_inspection_failed: "diagnostic.processInspectionFailed",
  empty_pid: "diagnostic.emptyPid",
  missing_tcp_port: "diagnostic.missingTcpPort",
  startup_cancelled: "diagnostic.startupCancelled",
  process_stopped: "diagnostic.processStopped",
  port_conflict: "diagnostic.portConflict",
  remote_dependency_unavailable: "diagnostic.remoteDependencyUnavailable",
  remote_endpoint_missing: "diagnostic.remoteEndpointMissing",
  control_required: "diagnostic.controlRequired",
  file_not_found: "diagnostic.fileNotFound",
  permission_denied: "diagnostic.permissionDenied",
  address_in_use: "diagnostic.addressInUse",
  connection_refused: "diagnostic.connectionRefused",
  timeout: "diagnostic.timeout",
  temporarily_unavailable: "diagnostic.temporarilyUnavailable",
  missing_variable: "diagnostic.missingVariable",
  missing_workspace: "diagnostic.missingWorkspace",
  invalid_dotenv: "diagnostic.invalidDotenv",
  unknown_resource: "diagnostic.unknownResource",
  unknown_scope: "diagnostic.unknownScope",
  unknown_profile: "diagnostic.unknownProfile",
  unknown_control: "diagnostic.unknownControl",
  unknown_connection: "diagnostic.unknownConnection",
  resource_in_use: "diagnostic.resourceInUse",
  dependency_cycle: "diagnostic.dependencyCycle",
  unresolved_dependency: "diagnostic.unresolvedDependency",
  ps_failed: "diagnostic.psFailed",
  private_directory: "diagnostic.privateDirectory",
  snapshot_bind: "diagnostic.snapshotBind",
  remote_scope_unavailable: "diagnostic.remoteScopeUnavailable",
  not_published: "diagnostic.notPublished",
  dependency_unhealthy: "diagnostic.dependencyUnhealthy",
  dependency_unavailable: "diagnostic.dependencyUnavailable",
  control_unavailable: "diagnostic.controlUnavailable",
  dependency_not_ready: "diagnostic.dependencyNotReady",
  command_failed: "diagnostic.commandSignalled",
  command_signalled: "diagnostic.commandSignalled",
  outcome_started: "state.started",
  outcome_stopped: "state.stopped",
  outcome_optional_unavailable: "diagnostic.optionalUnavailable",
  outcome_optional_failed: "diagnostic.optionalFailed",
  operation_denied: "diagnostic.operationDenied",
  cleanup_failed: "diagnostic.cleanupFailed",
  queued: "state.queued",
  checking_settings: "diagnostic.checkingSettings",
  checking_dependencies: "diagnostic.checkingDependencies",
  remote_verified: "diagnostic.remoteVerified",
  resource_available: "diagnostic.resourceAvailable",
  optional_unavailable: "diagnostic.optionalUnavailable",
  optional_failed: "diagnostic.optionalFailed",
  running_action: "diagnostic.runningAction",
  starting: "state.starting",
  started: "state.started",
  already_running: "diagnostic.alreadyRunning",
  stopping: "state.stopping",
  stopped: "state.stopped",
  command_completed: "diagnostic.commandCompleted",
  cancelling_startup: "diagnostic.cancellingStartup",
  starting_compose: "diagnostic.startingCompose",
  starting_process: "diagnostic.startingProcess",
  readiness_check: "diagnostic.readinessCheck",
  before_start: "state.preparing",
  after_start: "diagnostic.afterStart",
  before_stop: "diagnostic.beforeStop",
};

// Every server diagnostic has a message. Keep one authoritative code list.
export const DiagnosticCode = Object.freeze(
  Object.fromEntries(Object.keys(messages).map((code) => [code, code])),
);

const denied = {
  [Op.Start]: "common.startDenied",
  [Op.Stop]: "common.stopDenied",
  [Op.Restart]: "common.restartDenied",
  [Op.Logs]: "common.logsDenied",
  [Op.Exec]: "common.execDenied",
};
const methods = {
  [Control.Local]: "resources.process",
  [Control.Command]: "common.command",
  [Control.Compose]: "Compose",
};

function render(code, p, t, locale) {
  if (!Object.hasOwn(messages, code)) return t("diagnostic.executionFailed");
  const key = messages[code];
  switch (code) {
    case DiagnosticCode.operation_denied:
      return t(Object.hasOwn(denied, p.operation) ? denied[p.operation] : key);
    case DiagnosticCode.cleanup_failed:
      return t(key) + " " + p.resources;
    case DiagnosticCode.command_failed:
    case DiagnosticCode.command_signalled:
      return t(key, {
        command: p.command,
        reason:
          code === DiagnosticCode.command_failed
            ? t("common.exitStatus") + ": " + p.exit_code
            : t("common.signal") + ": " + p.signal,
      });
    case DiagnosticCode.control_unavailable:
      return t(key, {
        ...p,
        method: t(methods[p.method] ?? p.method),
        mode: t(p.mode),
      });
    case DiagnosticCode.dependency_not_ready:
      return t(key, {
        condition:
          p.condition === Readiness.Healthy
            ? t("state.healthy")
            : t(p.condition),
      });
    case DiagnosticCode.before_start:
    case DiagnosticCode.after_start:
    case DiagnosticCode.before_stop:
      return t(key) + " - " + p.step + "/" + p.total;
    case DiagnosticCode.readiness_check: {
      const label = (value) =>
        locale !== Language.English && Object.hasOwn(states, value)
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
