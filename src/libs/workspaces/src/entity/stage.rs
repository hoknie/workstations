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
pub enum Stage {
    Log,
    Hook,
    Launch,
    Waiting,
    Queued,
    Starting,
    Running,
    Done,
    Failed,
    Stopping,
    Stopped,
    Cancelled,
    Preparing,
}
