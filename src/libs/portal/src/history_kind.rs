#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    strum::AsRefStr,
    strum::EnumString,
    strum::Display,
    serde::Serialize,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    Operations,
    Audit,
    Notifications,
}
impl HistoryKind {
    pub fn record(self) -> &'static str {
        match self {
            Self::Operations => "operation",
            Self::Audit => "audit",
            Self::Notifications => "notifications",
        }
    }
}
