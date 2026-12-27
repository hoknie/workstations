use crate::portal::now;
use authorization::AuthorizationRule;
use authorization::AuthorizationTarget;
use authorization::{Decision, decide, visible};

#[derive(Clone, Debug)]
pub(crate) struct Actor {
    pub id: String,
    pub name: String,
    pub admin: bool,
    pub(in crate::portal::access) owner: bool,
    pub(in crate::portal::access) rules: Vec<AuthorizationRule>,
    pub(in crate::portal::access) authentication: super::super::session_state::SessionState,
}

impl Actor {
    pub fn root() -> Self {
        Self {
            id: "local".into(),
            name: "Personal".into(),
            admin: true,
            owner: true,
            rules: Vec::new(),
            authentication: super::super::session_state::SessionState {
                fresh_until: i64::MAX,
                session: None,
                local: true,
            },
        }
    }

    pub fn visible(&self, workspace: &str) -> bool {
        self.authentication.local || visible(&self.rules, workspace)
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
                .filter_map(|rule| rule.profile.as_deref())
                .all(|profile| self.allowed(workspace, profile, resource, action))
    }

    pub fn recent(&self) -> bool {
        self.authentication.fresh_until > now()
    }

    pub(in crate::portal::access) fn decision(
        &self,
        workspace: &str,
        profile: &str,
        resource: &str,
        action: &str,
    ) -> Decision {
        if self.authentication.local {
            return Decision {
                allowed_by: vec!["local".into()],
                denied_by: vec![],
            };
        }
        decide(
            &self.rules,
            AuthorizationTarget {
                workspace,
                profile,
                resource,
            },
            action,
        )
    }
}

#[cfg(test)]
impl Actor {
    pub(crate) fn with_rules(rules: Vec<AuthorizationRule>) -> Self {
        Self {
            id: "fixture".into(),
            name: "Fixture".into(),
            admin: false,
            owner: false,
            rules,
            authentication: Default::default(),
        }
    }
}
