#[derive(
    Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, strum::AsRefStr, strum::VariantArray,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum WaitKind {
    Dependencies,
    Consumers,
    Slot,
    Blocked,
}
