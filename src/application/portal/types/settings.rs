use std::path::PathBuf;
#[derive(Clone)]
pub(crate) struct PortalSettings {
    pub home: PathBuf,
    pub path: PathBuf,
    pub had_file: bool,
    pub cfg: serde_json::Value,
    pub team: bool,
    pub origin: String,
    pub token: String,
}
