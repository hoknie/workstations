use crate::OperationStatus;
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::AsRefStr, strum::Display)]
#[strum(serialize_all = "snake_case")]
pub enum OperationFailure {
    AccessDenied,
    InvalidSelection,
    ConfigurationChanged,
    SessionExpired,
    QueueExpired,
    AgentUnavailable,
    ExecutionFailed,
    OutcomeUnknown,
    StorageUnavailable,
}
impl std::error::Error for OperationFailure {}
impl OperationFailure {
    pub fn status(self) -> OperationStatus {
        match self {
            Self::OutcomeUnknown => OperationStatus::Unknown,
            _ => OperationStatus::Failed,
        }
    }
}
