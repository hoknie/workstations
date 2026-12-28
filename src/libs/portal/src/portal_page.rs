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
pub enum PortalPage {
    W,
    Workspaces,
    Overview,
    Issues,
    Favorites,
    Servers,
    Activity,
    Settings,
    Admin,
    Administration,
    Org,
    Notifications,
    Organizations,
    Login,
    Setup,
    System,
    #[strum(serialize = "")]
    #[serde(rename = "")]
    Root,
}
