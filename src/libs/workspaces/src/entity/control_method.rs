#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    strum::EnumString,
    strum::AsRefStr,
    strum::Display,
    strum::VariantArray,
    serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ControlMethod {
    Local,
    Compose,
    Command,
}

impl ControlMethod {
    pub const API: &'static str = "api";
    pub fn published(&self, remote: bool) -> &str {
        if remote { Self::API } else { self.as_ref() }
    }
}
