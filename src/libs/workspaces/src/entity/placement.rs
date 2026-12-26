use serde_json::Value;

pub struct Placement {
    pub profile_scope: String,
    pub profile_method: Option<crate::ControlMethod>,
    pub scope: String,
    pub method: crate::ControlMethod,
    pub control: Value,
    pub remote: bool,
    pub readonly: bool,
}
