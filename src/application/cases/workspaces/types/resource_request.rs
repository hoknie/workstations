#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceRequest {
    pub(in crate::cases::workspaces) resource: String,
    pub(in crate::cases::workspaces) action: String,
    #[serde(default)]
    pub(in crate::cases::workspaces) instance: String,
    #[serde(default)]
    pub(in crate::cases::workspaces) log_offset: u16,
    #[serde(default)]
    pub(in crate::cases::workspaces) expected_profile: Option<String>,
}
