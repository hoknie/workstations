use crate::{AuthorizationTarget, GrantKey, Permission};
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct AuthorizationRule {
    pub workspace: Option<String>,
    pub profile: Option<String>,
    pub resource: Option<String>,
    pub allow: Vec<Permission>,
    pub deny: Vec<Permission>,
    pub source: String,
}

impl AuthorizationRule {
    pub fn decode(value: &Value) -> Option<Self> {
        let permissions = |key: GrantKey| -> Option<Vec<Permission>> {
            let Some(list) = value.get(key.as_ref()) else {
                return Some(vec![]);
            };
            list.as_array()?
                .iter()
                .map(|id| Permission::parse(id.as_str()?))
                .collect()
        };
        let selector = |key: GrantKey| -> Option<Option<String>> {
            match value.get(key.as_ref()) {
                None => Some(None),
                Some(id) => Some(Some(id.as_str()?.to_owned())),
            }
        };
        if !value
            .as_object()?
            .keys()
            .all(|key| key == "source" || key.parse::<GrantKey>().is_ok())
        {
            return None;
        }
        Some(Self {
            workspace: selector(GrantKey::Workspace)?,
            profile: selector(GrantKey::Profile)?,
            resource: selector(GrantKey::Resource)?,
            allow: permissions(GrantKey::Allow)?,
            deny: permissions(GrantKey::Deny)?,
            source: value["source"].as_str().unwrap_or("policy").to_owned(),
        })
    }
    pub fn matches_workspace(&self, id: &str) -> bool {
        self.workspace
            .as_deref()
            .is_none_or(|pattern| pattern == "*" || pattern == id)
    }
    pub fn applies(&self, target: AuthorizationTarget<'_>) -> bool {
        let matches = |selector: Option<&str>, value: &str| {
            selector.is_none_or(|pattern| pattern == "*" || pattern == value)
        };
        self.matches_workspace(target.workspace)
            && matches(self.profile.as_deref(), target.profile)
            && matches(self.resource.as_deref(), target.resource)
    }
}
