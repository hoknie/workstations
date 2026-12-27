#[derive(
    Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::VariantArray, strum::Display,
)]
pub(in crate::portal) enum AuditOutcome {
    #[strum(serialize = "accepted")]
    Accepted,
    #[strum(serialize = "requested")]
    Requested,
    #[strum(serialize = "denied")]
    Denied,
    #[strum(serialize = "failed")]
    Failed,
    #[strum(serialize = "succeeded")]
    Succeeded,
    #[strum(serialize = "pending")]
    Pending,
    #[strum(serialize = "issued")]
    Issued,
}
