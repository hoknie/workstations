#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    strum::VariantArray,
    strum::EnumString,
    strum::Display,
    strum::AsRefStr,
    serde::Serialize,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Pending,
    AwaitingApproval,
    Running,
    Reconnecting,
    Succeeded,
    Failed,
    Cancelled,
    Unknown,
}
impl OperationStatus {
    pub fn recovered(self) -> Self {
        match self {
            Self::Running => Self::Unknown,
            Self::Pending | Self::AwaitingApproval | Self::Reconnecting => Self::Cancelled,
            terminal => terminal,
        }
    }
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Pending | Self::AwaitingApproval | Self::Running | Self::Reconnecting
        )
    }
}
