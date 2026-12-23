use serde_json::Value;

pub struct Placement {
    pub profile_scope: String,
    pub profile_method: Option<String>,
    pub scope: String,
    pub method: String,
    pub control: Value,
    pub remote: bool,
    pub readonly: bool,
}
