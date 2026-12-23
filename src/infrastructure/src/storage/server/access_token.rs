use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Grants = BTreeMap<String, BTreeSet<String>>;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AccessToken {
    pub digest: [u8; 32],
    // None follows a named YAML policy. Removing it disables the key.
    pub grants: Option<Grants>,
    pub expires_at: Option<u64>,
}
