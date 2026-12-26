#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::AsRefStr,
    strum::EnumString,
    strum::VariantArray,
    serde::Serialize,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Action {
    View,
    Logs,
    Download,
    Start,
    Stop,
    Restart,
    ForceStop,
    #[strum(serialize = "action:*")]
    #[serde(rename = "action:*")]
    NamedActions,
    Placement,
    Profile,
    Switch,
    Bind,
    Runtime,
    Variables,
    Reveal,
    History,
    Output,
    Cancel,
    Approve,
    Audit,
    Config,
    ConfigEdit,
    Inventory,
    Backup,
    Admin,
    Users,
    Roles,
    Tokens,
    Settings,
    Book,
    Extend,
    Release,
    Override,
    #[strum(serialize = "*")]
    #[serde(rename = "*")]
    All,
}

impl Action {
    pub const RESTRICTED: &[Self] = &[
        Self::Admin,
        Self::Users,
        Self::Roles,
        Self::Tokens,
        Self::Settings,
        Self::Reveal,
        Self::ConfigEdit,
        Self::Backup,
    ];
    pub fn assignable() -> Vec<Self> {
        use strum::VariantArray;
        Self::VARIANTS
            .iter()
            .copied()
            .filter(|a| *a != Self::All)
            .collect()
    }
    pub fn valid(value: &str) -> bool {
        value.parse::<Self>().is_ok()
            || value
                .strip_prefix("action:")
                .is_some_and(|name| !name.is_empty())
    }
    pub fn covers(self, requested: &str) -> bool {
        self == Self::All
            || self.as_ref() == requested
            || (self == Self::NamedActions && requested.starts_with("action:"))
    }
}
