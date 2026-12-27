pub use super::binding::Binding;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
