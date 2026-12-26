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
pub enum Readiness {
    Healthy,
    Started,
    Completed,
    Available,
    #[strum(serialize = "")]
    #[serde(rename = "")]
    Default,
}
