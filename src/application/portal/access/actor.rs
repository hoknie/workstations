use crate::portal::now;
use authorization::{Decision, decide, visible};
use serde_json::Value;

#[derive(Clone, Debug)]
pub(crate) struct Actor {
    pub id: String,
    pub name: String,
    pub admin: bool,
    pub(super) owner: bool,
    pub(super) rules: Vec<Value>,
    pub(super) fresh_until: i64,
    pub(super) session: Option<String>,
    pub(super) local: bool,
}

impl Actor {
    pub fn root() -> Self {
        Self {
            id: "local".into(),
            name: "Personal".into(),
            admin: true,
            owner: true,
            rules: Vec::new(),
            fresh_until: i64::MAX,
            session: None,
            local: true,
        }
    }

    pub fn visible(&self, workspace: &str) -> bool {
        self.local || visible(&self.rules, workspace)
    }

    pub fn allowed(
        &self,
        workspace: &str,
        profile: &str,
        resource: &str,
        action: impl AsRef<str>,
    ) -> bool {
        self.decision(workspace, profile, resource, action.as_ref())
            .allowed()
    }

    // Legacy peers do not identify the active profile. Every possible profile
    // must permit the action, including the fallback for an unlisted profile.
    pub fn allowed_unprofiled(&self, workspace: &str, resource: &str, action: &str) -> bool {
        self.allowed(workspace, "", resource, action)
            && self
                .rules
                .iter()
                .filter_map(|rule| rule[authorization::GrantKey::Profile.as_ref()].as_str())
                .all(|profile| self.allowed(workspace, profile, resource, action))
    }

    pub fn recent(&self) -> bool {
        self.fresh_until > now()
    }

    pub(super) fn decision(
        &self,
        workspace: &str,
        profile: &str,
        resource: &str,
        action: &str,
    ) -> Decision {
        if self.local {
            return Decision {
                allowed_by: vec!["local".into()],
                denied_by: vec![],
            };
        }
        decide(&self.rules, workspace, profile, resource, action)
    }
}
