#[derive(
    clap::ValueEnum,
    serde::Serialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::EnumString,
    strum::AsRefStr,
    strum::Display,
    strum::VariantArray,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub(crate) enum AdminAction {
    List,
    #[value(skip)]
    Effective,
    Save,
    Remove,
    Rotate,
}
