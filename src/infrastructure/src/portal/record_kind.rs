#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    strum::AsRefStr,
    strum::EnumString,
    strum::Display,
    serde::Serialize,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    Operation,
    Sessions,
    Workspace,
    Users,
    Touch,
    OrgSession,
    OrgCatalog,
    Organization,
    Meta,
    Device,
    AgentLink,
    Enrollment,
    Notifications,
    Bootstrap,
    RemovedUsers,
    Settings,
    Observed,
    Preferences,
    Pair,
    Audit,
    Tokens,
    OidcState,
    Invitations,
    Session,
    Groups,
    Roles,
}
impl RecordKind {
    pub fn transient(self) -> bool {
        matches!(
            self,
            Self::Session
                | Self::Sessions
                | Self::AgentLink
                | Self::Pair
                | Self::Bootstrap
                | Self::OrgSession
                | Self::OrgCatalog
                | Self::OidcState
        )
    }
}
