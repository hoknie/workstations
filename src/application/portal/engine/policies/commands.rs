use super::target::names;
use crate::portal::Actor;
use anyhow::Result;
use serde_json::Value;

impl Actor {
    pub(in crate::portal::engine) fn authorize_command(
        &self,
        workspace: &str,
        request: &Value,
        meta: &Value,
    ) -> Result<Value> {
        let policy = self.command_policy(workspace, request, meta)?;
        let mut targets = names(request)?;
        let stack = targets.is_empty() && policy.action.is_stack();
        let next = policy.destination()?;
        if targets.is_empty() {
            policy.select_workspace(next, &mut targets)?;
        }
        let operation = policy.authorize_targets(&targets)?;
        policy.check_delegation(&targets)?;
        policy.payload(&targets, operation, next, stack)
    }
}
