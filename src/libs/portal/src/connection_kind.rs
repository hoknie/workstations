#[derive(Clone, Copy, strum::AsRefStr, strum::VariantArray, serde::Serialize)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    Local,
    Remote,
    Reverse,
}
