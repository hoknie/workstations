#[derive(
    Default,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::AsRefStr,
    strum::VariantArray,
    strum::EnumString,
)]
#[strum(serialize_all = "snake_case")]
pub enum ServerAction {
    #[default]
    Status,
    Enable,
    Disable,
    Reset,
    Generate,
    Issue,
    Revoke,
}
impl ServerAction {
    pub fn changes_default_token(self) -> bool {
        matches!(self, Self::Generate | Self::Revoke)
    }
}
