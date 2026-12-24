use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub action: String,
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub no_deps: bool,
    #[serde(default)]
    pub names: Vec<String>,
    pub profile: Option<String>,
    pub next_profile: Option<String>,
    pub binding: Option<workspaces::dto::selection::Binding>,
    #[serde(default)]
    pub log_offset: u16,
    pub task: Option<String>,
    pub ttl_seconds: Option<u64>,
    pub token_name: Option<String>,
    pub grants: Option<infrastructure::storage::server::Grants>,
}
