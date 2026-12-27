#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::VariantArray, strum::Display,
)]
pub(in crate::portal) enum AuditEvent {
    #[strum(serialize = "login")]
    Login,
    #[strum(serialize = "logout")]
    Logout,
    #[strum(serialize = "revoke")]
    Revoke,
    #[strum(serialize = "backup")]
    Backup,
    #[strum(serialize = "bootstrap")]
    Bootstrap,
    #[strum(serialize = "enrollment.issue")]
    EnrollmentIssue,
    #[strum(serialize = "enrollment.revoke")]
    EnrollmentRevoke,
    #[strum(serialize = "agent.connect")]
    AgentConnect,
    #[strum(serialize = "agent.disconnect")]
    AgentDisconnect,
    #[strum(serialize = "workspace.save")]
    WorkspaceSave,
    #[strum(serialize = "workspace.remove")]
    WorkspaceRemove,
    #[strum(serialize = "config.write")]
    ConfigWrite,
    #[strum(serialize = "admin")]
    Admin,
    #[strum(serialize = "pair")]
    Pair,
    #[strum(serialize = "operation")]
    Operation,
    #[strum(serialize = "reconcile")]
    Reconcile,
}
