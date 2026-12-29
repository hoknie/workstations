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
pub enum ResourceState {
    Running,
    Stopped,
    Paused,
    Restarting,
    Created,
    Exited,
    Absent,
    Manual,
    Unknown,
    Unreported,
    Preview,
    Dead,
    Removing,
    Remote,
}
