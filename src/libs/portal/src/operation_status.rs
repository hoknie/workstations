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
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Pending | Self::AwaitingApproval | Self::Running | Self::Reconnecting
        )
    }
}
