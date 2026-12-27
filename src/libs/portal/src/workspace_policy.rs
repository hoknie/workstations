use crate::{ApprovalPolicy, OperationRequest, Risk};
use anyhow::{Result, ensure};
use serde_json::Value;
use workspaces::Operation;

pub struct WorkspacePolicy<'a> {
    name: Option<&'a str>,
    critical: bool,
    task_critical: bool,
    task_approval: bool,
    approval: ApprovalPolicy,
}
impl<'a> WorkspacePolicy<'a> {
    pub fn decode(entry: &'a Value, task: Option<&str>) -> Self {
        let named = &entry["actions"][task.unwrap_or_default()];
        Self {
            name: entry["name"].as_str(),
            critical: entry["criticality"] == Risk::High.as_ref(),
            task_critical: named["risk"] == Risk::High.as_ref(),
            task_approval: named["approval"] == true,
            approval: ApprovalPolicy::decode(&entry["approval"]),
        }
    }
    pub fn high_risk(&self, request: &OperationRequest<'_>) -> bool {
        self.critical
            || (!request.action.is_stack() && request.targets > 1)
            || (request.targets == 0
                && matches!(request.action, Operation::Stop | Operation::Restart))
            || request.action == Operation::ForceStop
            || request.force
            || request.action == Operation::Action && self.task_critical
    }
    pub fn validate(&self, request: &OperationRequest<'_>, recent: bool) -> Result<()> {
        ensure!(
            !self.high_risk(request)
                || recent && request.confirmation.is_some() && request.confirmation == self.name,
            "type the workspace name and sign in again if necessary"
        );
        Ok(())
    }
    pub fn approval_required(&self, action: Operation) -> bool {
        self.approval.requires(action) || action == Operation::Action && self.task_approval
    }
}
