use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<String>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct Selection {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub profiles: BTreeMap<String, BTreeMap<String, Binding>>,
}
impl Selection {
    pub fn bind(&mut self, profile: &str, name: String, binding: Binding) {
        let map = self.profiles.entry(profile.to_owned()).or_default();
        if binding == Binding::default() {
            map.remove(&name);
        } else {
            map.insert(name, binding);
        }
    }
}
