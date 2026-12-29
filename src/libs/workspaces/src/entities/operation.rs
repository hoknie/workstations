#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::AsRefStr,
    strum::Display,
    strum::VariantArray,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Operation {
    Start,
    Stop,
    Restart,
    Up,
    Down,
    UpOnly,
    RestartOnly,
    ForceStop,
    Logs,
    Action,
    Status,
    Profile,
    Switch,
    Placement,
    Bind,
    Variables,
    Runtime,
    Inspect,
    Observe,
    Layout,
    InspectLayout,
    Admin,
    Portal,
    Describe,
    Exec,
    Activity,
    Unwatch,
    Cancel,
}

impl Operation {
    pub fn is_stack(self) -> bool {
        matches!(self, Self::Start | Self::Stop | Self::Restart)
    }
    pub fn is_peer(self) -> bool {
        self.is_stack() || self == Self::Logs
    }
    pub fn is_read(self) -> bool {
        matches!(
            self,
            Self::Observe
                | Self::Layout
                | Self::InspectLayout
                | Self::Logs
                | Self::Inspect
                | Self::Placement
                | Self::Variables
                | Self::Runtime
        )
    }
    pub fn permission(self) -> Self {
        match self {
            Self::Up | Self::UpOnly => Self::Start,
            Self::RestartOnly => Self::Restart,
            Self::Down | Self::ForceStop => Self::Stop,
            other => other,
        }
    }
}
