#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceRequest {
    pub(super) resource: String,
    pub(super) action: String,
    #[serde(default)]
    pub(super) instance: String,
    #[serde(default)]
    pub(super) log_offset: u16,
    #[serde(default)]
    pub(super) expected_profile: Option<String>,
}
