#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum ServerAction {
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
