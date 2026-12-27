use crate::{Availability, OperationStatus};

#[derive(Clone, Copy, strum::VariantArray, strum::EnumString, strum::AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum NotificationFilter {
    All,
    Unread,
    Errors,
}

impl NotificationFilter {
    pub fn matches(self, read: bool, status: &str) -> bool {
        match self {
            Self::All => true,
            Self::Unread => !read,
            Self::Errors => {
                matches!(
                    status.parse::<OperationStatus>(),
                    Ok(OperationStatus::Failed | OperationStatus::Unknown)
                ) || matches!(
                    status.parse::<Availability>(),
                    Ok(Availability::Offline | Availability::Unhealthy)
                )
            }
        }
    }
}
