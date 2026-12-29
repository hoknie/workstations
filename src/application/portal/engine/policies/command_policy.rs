use super::target::allowed;
use crate::portal::Actor;
use anyhow::{Context, Result, ensure};
use authorization::AuthorizationTarget;
use portal_domain::OperationFailure::ConfigurationChanged;
use serde_json::Value;
use workspaces::{Operation, items, text};

pub(super) struct CommandPolicy<'a> {
    pub actor: &'a Actor,
    pub workspace: &'a str,
    pub request: &'a Value,
    pub meta: &'a Value,
    pub profile: &'a str,
    pub action: Operation,
}

impl Actor {
    pub(super) fn command_policy<'a>(
        &'a self,
        workspace: &'a str,
        request: &'a Value,
        meta: &'a Value,
    ) -> Result<CommandPolicy<'a>> {
        let profile = meta["profile"].as_str().context("missing active profile")?;
        let action = text(&request["action"])
            .parse()
            .context("unsupported workspace operation")?;
        ensure!(
            meta["preview"] != true || action == Operation::Placement,
            "preview is read-only"
        );
        ensure!(
            request["expected_profile"]
                .as_str()
                .is_none_or(|p| p == profile)
                && (request["expected_revision"].is_null()
                    || request["expected_revision"] == meta["revision"]),
            ConfigurationChanged
        );
        Ok(CommandPolicy {
            actor: self,
            workspace,
            request,
            meta,
            profile,
            action,
        })
    }
}

impl<'a> CommandPolicy<'a> {
    pub fn permits(&self, profile: &str, resource: &str, action: impl AsRef<str>) -> bool {
        allowed(
            self.actor,
            AuthorizationTarget {
                workspace: self.workspace,
                profile,
                resource,
            },
            action.as_ref(),
        )
    }
    pub fn services(&self) -> impl Iterator<Item = &'a Value> {
        items(&self.meta["services"])
    }
    pub fn startable(&self) -> Vec<&'a str> {
        self.services()
            .map(|row| text(&row["name"]))
            .filter(|id| self.permits(self.profile, id, Operation::Start))
            .collect()
    }
}
