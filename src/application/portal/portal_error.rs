#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::Display)]
pub(crate) enum PortalError {
    #[strum(serialize = "sign in again")]
    SignInAgain,
    #[strum(serialize = "disconnect the workspace agent first")]
    AgentLinked,
    #[strum(serialize = "invalid or expired workspace join token")]
    InvalidJoinToken,
    #[strum(serialize = "busy")]
    Busy,
    #[strum(serialize = "revision conflict")]
    RevisionConflict,
    #[strum(serialize = "request conflict")]
    RequestConflict,
    #[strum(serialize = "not found")]
    NotFound,
    #[strum(serialize = "workspace unavailable")]
    WorkspaceUnavailable,
    #[strum(serialize = "organization unavailable")]
    OrganizationUnavailable,
    #[strum(serialize = "configuration access denied")]
    ConfigurationAccessDenied,
    #[strum(serialize = "permission denied or invalid selection")]
    PermissionDeniedOrInvalidSelection,
    #[strum(serialize = "admin required")]
    AdminRequired,
    #[strum(serialize = "audit denied")]
    AuditDenied,
    #[strum(serialize = "denied")]
    Denied,
    #[strum(
        serialize = "agent token supplied instead of a team profile code; use ws portal catalog join"
    )]
    AgentTokenInsteadOfCode,
    #[strum(serialize = "pairing code rejected")]
    PairRejected,
    #[strum(serialize = "organization session rejected")]
    OrgSessionRejected,
    #[strum(serialize = "invalid enrollment name")]
    InvalidEnrollmentName,
    #[strum(serialize = "enrollment no longer pending")]
    EnrollmentGone,
}
impl std::error::Error for PortalError {}
