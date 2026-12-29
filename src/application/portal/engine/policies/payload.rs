use super::command_policy::CommandPolicy;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use workspaces::Operation as Op;

// Never forward caller-supplied grants, paths or environment overrides.
impl CommandPolicy<'_> {
    pub(super) fn payload(
        &self,
        targets: &[String],
        operation: Op,
        next: &str,
        stack: bool,
    ) -> Result<Value> {
        let request = self.request;
        let action = self.action;
        let task = request["task"].as_str();
        let offset = u16::try_from(request["log_offset"].as_u64().unwrap_or(0))?;
        ensure!(offset == 0 || action == Op::Logs, "unexpected log offset");
        ensure!(
            task.is_none() || matches!(action, Op::Action | Op::Variables),
            "unexpected task"
        );
        let binding = match action {
            Op::Bind if request["binding"].is_object() => request["binding"].clone(),
            Op::Bind => json!({"scope":request["scope"],"control":request["control"]}),
            _ => Value::Null,
        };
        Ok(json!({
           "action":action,"operation":operation,"resources":targets,"profile":self.profile,
           "stack":stack,"next_profile":next,"startable":self.startable(),"task":task,"binding":binding,"log_offset":offset,
           "no_deps":request["no_deps"]==true,"revision":self.meta["revision"]
        }))
    }
}
