use crate::{OperationFailure, OperationStatus};

#[derive(Debug, PartialEq, Eq)]
pub enum OperationResult<T> {
    Succeeded(T),
    Cancelled,
    Failed(OperationFailure),
}
impl<T> OperationResult<T> {
    pub fn finish(outcome: Result<T, OperationFailure>, cancelling: bool) -> Self {
        match outcome {
            Ok(output) => Self::Succeeded(output),
            Err(_) if cancelling => Self::Cancelled,
            Err(failure) => Self::Failed(failure),
        }
    }
    pub fn status(&self) -> OperationStatus {
        match self {
            Self::Succeeded(_) => OperationStatus::Succeeded,
            Self::Cancelled => OperationStatus::Cancelled,
            Self::Failed(failure) => failure.status(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uncertainty_requires_lost_delivery() {
        let denied = OperationResult::<()>::finish(Err(OperationFailure::AccessDenied), false);
        assert_eq!(denied.status(), OperationStatus::Failed);
        let lost = OperationResult::<()>::finish(Err(OperationFailure::OutcomeUnknown), false);
        assert_eq!(lost.status(), OperationStatus::Unknown);
        assert_eq!(
            OperationResult::finish(Ok(()), true).status(),
            OperationStatus::Succeeded
        );
        let cancelled = OperationResult::<()>::finish(Err(OperationFailure::ExecutionFailed), true);
        assert_eq!(cancelled.status(), OperationStatus::Cancelled);
    }
}
