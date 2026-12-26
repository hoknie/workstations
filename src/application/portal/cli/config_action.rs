#[derive(
    clap::Subcommand,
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
pub enum ConfigAction {
    /// Create a starter file without overwriting existing settings
    Init,
    /// Validate the configuration file
    Check,
    /// Print the resolved configuration
    Render,
    /// Update the local editor schema
    Sync,
}
