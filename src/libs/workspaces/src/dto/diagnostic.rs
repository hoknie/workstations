use serde::Serialize;
use serde_json::{Value, json};
use std::{fmt, io::ErrorKind};

/// Only declared parameters cross the dashboard boundary. English formatting
/// stays local, including details supplied by the OS or third-party libraries.
#[derive(Clone, Debug, Serialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub params: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Box<Self>>,
    #[serde(skip)]
    english: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.english)
    }
}

impl std::error::Error for Diagnostic {}

impl Diagnostic {
    pub fn at(mut self, resource: &str) -> Self {
        self.params["context"] = json!(resource);
        self.english = format!("{resource}: {}", self.english);
        self
    }

    pub fn caused_by(mut self, error: &anyhow::Error) -> Self {
        self.english = format!("{}: {error:#}", self.english);
        self.cause = Some(Box::new(Self::from_error(error)));
        self
    }

    pub fn from_error(error: &anyhow::Error) -> Self {
        if let Some(diagnostic) = error.downcast_ref::<Self>() {
            return diagnostic.clone();
        }
        let mut diagnostic = match error
            .downcast_ref::<std::io::Error>()
            .map(std::io::Error::kind)
        {
            Some(ErrorKind::NotFound) => Self::file_not_found(),
            Some(ErrorKind::PermissionDenied) => Self::permission_denied(),
            Some(ErrorKind::AddrInUse) => Self::address_in_use(),
            Some(ErrorKind::ConnectionRefused) => Self::connection_refused(),
            Some(ErrorKind::TimedOut) => Self::timeout(),
            Some(ErrorKind::WouldBlock) => Self::temporarily_unavailable(),
            _ => Self::execution_failed(),
        };
        diagnostic.english = format!("{error:#}");
        diagnostic
    }
}

// Constructor names are stable wire codes. The format literal is for the CLI.
macro_rules! diagnostics {
    ($($code:ident($($param:ident),*) => $text:literal;)*) => {
        #[allow(non_camel_case_types)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, strum::AsRefStr)]
        pub enum DiagnosticCode { $($code,)* }
        impl Diagnostic {
            $(pub fn $code($($param: impl fmt::Display + Serialize),*) -> Self {
                Self {
                    code: DiagnosticCode::$code,
                    params: json!({$((stringify!($param)): $param),*}),
                    cause: None,
                    english: format_args!($text, $($param = $param),*).to_string(),
                }
            })*
        }
    };
}

diagnostics! {
    oversized_line() => "[Oversized line skipped]";
    execution_failed() => "Execution failed";
    access_denied() => "Access denied";
    reopen_link() => "Reopen the link from the terminal";
    invalid_request() => "Invalid request";
    too_many_requests() => "Too many requests";
    missing_id() => "missing id";
    invalid_id() => "invalid id";
    workstation_busy() => "Workstation is busy";
    workspace_locked() => "workstation busy";
    no_active_operation() => "No active operation";
    operation_finished() => "Operation already finished";
    shutdown_not_cancellable() => "Shutdown cannot be cancelled";
    operation_cancelled() => "Operation cancelled";
    preview_read_only() => "preview is read-only";
    preview_publication() => "preview cannot publish resources";
    profile_changed() => "Profile changed. Refresh the page";
    profile_selected() => "Profile already selected";
    stack_stop_failed() => "Failed to stop the current stack";
    stack_start_failed() => "Failed to start the new stack";
    unexpected_resources() => "unexpected resource list";
    expected_resource() => "expected one resource";
    unknown_action() => "unknown action";
    invalid_binding() => "expected a binding only for bind";
    invalid_task() => "expected a task id only for action";
    action_required() => "action id required";
    action_forbidden() => "unknown or forbidden action";
    no_eligible_resources() => "no eligible resources";
    missing_destination() => "missing destination";
    invalid_destination() => "invalid destination";
    unsupported_read() => "unsupported read";
    invalid_switch() => "invalid switch request";
    invalid_admin_request() => "invalid admin request";
    missing_admin_task() => "missing admin task";
    unsupported_operation() => "unsupported operation";
    admin_preview() => "Server management is unavailable in the example";
    external_key() => "WS_PEER_KEY sets the key";
    unknown_server_action() => "Unknown server action";
    tls_invalid() => "invalid server.tls certificate or key";
    tls_required() => "network access requires TLS";
    missing_home() => "missing HOME";
    invalid_workspace_state() => "invalid workspace state";
    invalid_server_settings() => "invalid server settings";
    invalid_selection() => "invalid selection state";
    invalid_ssh_host() => "invalid SSH host";
    invalid_ssh_workspace() => "invalid ssh workspace";
    invalid_access_key() => "missing or invalid access key";
    https_required() => "expected HTTPS scope URL";
    peer_ca_missing() => "peer CA file not found";
    peer_unavailable() => "peer snapshot unavailable";
    instance_mismatch() => "instance mismatch";
    provided_variable_missing() => "provided variable is missing";
    expansion_too_large() => "expansion too large";
    cyclic_substitution() => "cyclic or excessively deep substitution";
    ssh_local_unsupported() => "SSH local processes unsupported";
    process_exited() => "process exited during startup";
    process_inspection_failed() => "cannot inspect process identity with ps";
    empty_pid() => "empty PID record";
    missing_tcp_port() => "missing tcp port";
    startup_cancelled() => "Startup cancelled";
    process_stopped() => "process stopped, check logs";
    port_conflict() => "health check already passes without a managed process, check for a port conflict";
    remote_dependency_unavailable() => "remote dependency unavailable";
    remote_endpoint_missing() => "missing remote endpoint";
    control_required() => "choose a control";
    file_not_found() => "No such file or directory";
    permission_denied() => "Permission denied";
    address_in_use() => "Address already in use";
    connection_refused() => "Connection refused";
    timeout() => "Operation timed out";
    temporarily_unavailable() => "Resource temporarily unavailable";
    missing_variable(variable) => "missing variable {variable}";
    missing_workspace(path) => "missing workspace {path}";
    invalid_dotenv(path) => "invalid dotenv {path}";
    unknown_resource(name) => "unknown resource {name}";
    unknown_scope(scope) => "unknown scope {scope}";
    unknown_profile(profile) => "unknown profile {profile}";
    unknown_control(control) => "unknown control {control}";
    unknown_connection(connection) => "unknown connection {connection}";
    resource_in_use(consumer) => "still needed by {consumer}";
    dependency_cycle(name) => "dependency cycle at {name}";
    unresolved_dependency(dependency) => "unresolved dependency {dependency}";
    ps_failed(pid) => "ps failed for PID {pid}";
    private_directory(path) => "expected private directory {path}";
    snapshot_bind(address) => "cannot bind snapshot API to {address}";
    remote_scope_unavailable(scope) => "remote scope {scope} unavailable";
    not_published(resource, scope) => "{resource} not published by {scope}";
    dependency_unhealthy(resource) => "{resource} not healthy";
    dependency_unavailable(resource) => "{resource} unavailable";
    control_unavailable(method, scope, mode) => "{method} unavailable for {scope}/{mode}";
    dependency_not_ready(condition) => "dependency not ready ({condition})";
    command_failed(command, exit_code) => "{command} failed (exit status: {exit_code})";
    command_signalled(command, signal) => "{command} failed (signal: {signal})";
    outcome_started() => "started";
    outcome_stopped() => "stopped";
    outcome_optional_unavailable() => "optional dependency unavailable";
    outcome_optional_failed() => "optional dependency failed";
    operation_denied(operation) => "{operation} denied";
    cleanup_failed(resources) => "Failed to stop {resources}";
    queued() => "Queued";
    checking_settings() => "Checking settings";
    checking_dependencies() => "Checking dependencies";
    remote_verified() => "Remote resource verified";
    resource_available() => "Resource available";
    optional_unavailable() => "Optional dependency unavailable";
    optional_failed() => "Optional dependency failed to start";
    running_action() => "Running action";
    starting() => "Starting";
    started() => "Started";
    already_running() => "already running";
    stopping() => "Stopping";
    stopped() => "Stopped";
    command_completed() => "Command completed";
    cancelling_startup() => "Cancelling startup";
    starting_compose() => "Starting Docker Compose";
    starting_process() => "Starting process";
    readiness_check(attempt, total, state, health) => "Readiness check {attempt}/{total} - {state} {health}";
    before_start(step, total) => "Preparing - {step}/{total}";
    after_start(step, total) => "After startup - {step}/{total}";
    before_stop(step, total) => "Before shutdown - {step}/{total}";
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_format_excludes_cli_and_external_text() {
        let failure = Diagnostic::missing_variable("PORT").at("api");
        assert_eq!(failure.to_string(), "api: missing variable PORT");
        assert_eq!(
            json!(failure),
            json!({"code":"missing_variable","params":{"variable":"PORT","context":"api"}})
        );
        let external = anyhow::anyhow!("secret");
        let nested = Diagnostic::stack_start_failed().caused_by(&external);
        assert_eq!(nested.to_string(), "Failed to start the new stack: secret");
        assert_eq!(
            json!(nested),
            json!({"code":"stack_start_failed","params":{},"cause":{"code":"execution_failed","params":{}}})
        );
    }
}
