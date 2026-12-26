use super::{PortalError, api::reauthenticate};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

pub(super) fn error_response(e: anyhow::Error) -> Response {
    use PortalError::*;
    let (code, msg) = match e.downcast_ref::<PortalError>() {
        Some(SignInAgain) => return reauthenticate(),
        Some(AgentLinked) => (409, "portal.agentLinked"),
        Some(InvalidJoinToken) => (400, "portal.invalidJoinToken"),
        Some(Busy) => (409, "Workspace busy"),
        Some(RevisionConflict | RequestConflict) => (409, "Revision conflict"),
        Some(NotFound) => (404, "Not found"),
        Some(WorkspaceUnavailable) => (503, "Workspace unavailable"),
        Some(OrganizationUnavailable) => (503, "portal.organizationUnavailable"),
        Some(AgentTokenInsteadOfCode) => (400, "portal.agentTokenInsteadOfCode"),
        Some(PairRejected) => (403, "portal.pairRejected"),
        Some(OrgSessionRejected) => (403, "portal.orgSessionRejected"),
        Some(InvalidEnrollmentName) => (400, "portal.invalidEnrollmentName"),
        Some(EnrollmentGone) => (409, "portal.enrollmentGone"),
        Some(
            ConfigurationAccessDenied
            | PermissionDeniedOrInvalidSelection
            | AdminRequired
            | AuditDenied
            | Denied,
        ) => (403, "Access denied"),
        None => (400, "Request refused"),
    };
    (
        StatusCode::from_u16(code).unwrap(),
        Json(json!({"error":msg})),
    )
        .into_response()
}
