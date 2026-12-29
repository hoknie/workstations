use super::command_policy::CommandPolicy;
use crate::portal::Actor;
use anyhow::{Context, Result, ensure};
use authorization::Action;
use portal_domain::OperationFailure::AccessDenied;
use serde_json::{Value, json};
use workspaces::{Operation as Op, items, strings};

impl Actor {
    // The prompt and execution must agree about every dependency that can start.
    pub(in crate::portal) fn dependency_effect(
        &self,
        workspace: &str,
        meta: &Value,
        name: &str,
    ) -> Result<Value> {
        let profile = meta["profile"].as_str().context("missing profile")?;
        ensure!(
            self.allowed(workspace, profile, name, Action::View),
            AccessDenied
        );
        let row = items(&meta["services"])
            .find(|r| r["name"] == name)
            .context("missing dependency")?;
        let start = row["remote"] != true
            && strings(&row["allowed"]).any(|op| op == Op::Start.as_ref())
            && self.allowed(workspace, profile, name, Action::Start);
        Ok(json!({"name":name,"start":start}))
    }
}

impl CommandPolicy<'_> {
    pub(super) fn check_delegation(&self, targets: &[String]) -> Result<()> {
        let Some(plan) = self.request.get("mcp_dependencies") else {
            return Ok(());
        };
        ensure!(
            self.action == Op::Restart
                && targets.len() == 1
                && self.request["expected_revision"].is_string()
                && self.permits(self.profile, &targets[0], Op::Start)
                && self.permits(self.profile, &targets[0], Op::Stop),
            AccessDenied
        );
        for dep in plan.as_array().context("invalid dependency plan")? {
            let name = dep["name"].as_str().context("invalid dependency")?;
            let current = self
                .actor
                .dependency_effect(self.workspace, self.meta, name)?;
            ensure!(dep["start"] == current["start"], AccessDenied);
        }
        Ok(())
    }
}
