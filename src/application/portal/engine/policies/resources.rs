use super::command_policy::CommandPolicy;
use anyhow::{Context, Result, ensure};
use authorization::Action;
use portal_domain::OperationFailure::AccessDenied;
use serde_json::Value;
use workspaces::{Operation as Op, items};

impl CommandPolicy<'_> {
    fn right(&self, targets: &[String]) -> Result<String> {
        let task = self.request["task"].as_str();
        match self.action {
            Op::Action => Ok(format!(
                "action:{}",
                task.filter(|t| !t.is_empty()).context("missing action")?
            )),
            Op::Variables if task.is_some() => {
                let id = targets.first().context("missing resource")?;
                ensure!(
                    self.actor.recent() && self.permits(self.profile, id, Action::Variables),
                    AccessDenied
                );
                Ok(Action::Reveal.as_ref().to_owned())
            }
            op => Ok(op.to_string()),
        }
    }
    pub(super) fn authorize_targets(&self, targets: &[String]) -> Result<Op> {
        let right = self.right(targets)?;
        let mut operation = self.action;
        for id in targets {
            ensure!(self.permits(self.profile, id, &right), AccessDenied);
            let row = self
                .services()
                .find(|r| r["name"] == *id)
                .context(AccessDenied)?;
            self.check_control(row, targets.len())?;
            if self.action == Op::Action {
                let named = items(&row["tasks"])
                    .find(|t| t["id"] == self.request["task"])
                    .context("action denied by workspace")?;
                if let Some(op) = named["operation"].as_str() {
                    ensure!(self.permits(self.profile, id, op), AccessDenied);
                    operation = op.parse().context("unsupported task operation")?;
                }
            }
        }
        Ok(operation)
    }
    fn check_control(&self, row: &Value, count: usize) -> Result<()> {
        if row["remote"] == true {
            ensure!(
                count == 1 && (self.action.is_peer() || self.action == Op::Bind),
                "unsupported peer operation"
            );
        }
        if self.action.is_peer() || self.action == Op::ForceStop {
            let permission = self.action.permission();
            ensure!(
                items(&row["allowed"]).any(|op| op == permission.as_ref()),
                "operation denied by workspace"
            );
        }
        Ok(())
    }
}
