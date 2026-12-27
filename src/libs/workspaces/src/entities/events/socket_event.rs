#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    strum::AsRefStr,
    strum::VariantArray,
    strum::EnumString,
    strum::Display,
    serde::Serialize,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum SocketEvent {
    Ready,
    BindingsChanged,
    AdminChanged,
    Started,
    Finished,
    Progress,
    Result,
    Status,
    Logs,
}
