#[derive(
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
pub(super) enum AdminAction {
    List,
    Effective,
    Save,
    Remove,
    Rotate,
}
