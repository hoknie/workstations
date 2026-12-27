pub use super::dependency::Dependency;
use crate::ControlMethod;
use crate::{Hook, Operation};
use serde_json::Value;

pub struct Resource {
    pub binding: Option<crate::transfers::selection::Binding>,
    pub name: String,
    pub kind: crate::ResourceKind,
    pub raw: Value,
    pub placement: super::placement::Placement,
    pub links: Vec<String>,
    pub dependencies: Vec<Dependency>,
}

impl Resource {
    pub fn permits(&self, action: Operation) -> bool {
        let permissions = &self.placement.control["permissions"];
        if self.placement.remote || permissions[action.as_ref()] == false {
            return false;
        }
        if action == Operation::Logs {
            return self.placement.method != ControlMethod::Command;
        }
        if self.placement.readonly {
            return false;
        }
        let hook_allowed = |event: Hook| {
            permissions[Operation::Exec.as_ref()] != false
                || self.placement.control["hooks"][event.as_ref()].is_null()
        };
        match action {
            Operation::Start => hook_allowed(Hook::BeforeStart) && hook_allowed(Hook::AfterStart),
            Operation::Stop => {
                self.placement.method != ControlMethod::Command && hook_allowed(Hook::BeforeStop)
            }
            Operation::Restart => self.permits(Operation::Start) && self.permits(Operation::Stop),
            Operation::Exec => true,
            _ => false,
        }
    }

    pub fn permits_remote(&self, doc: &Value, action: Operation) -> bool {
        let control = &self.raw["control"];
        self.placement.control["permissions"][action.as_ref()] != false
            && (action == Operation::Logs
                || (doc["scopes"]["registry"][&self.placement.scope]["read_only"] == false
                    && control["immutable"] != true
                    && control["read_only"] != true
                    && self.placement.control["immutable"] != true
                    && self.placement.control["read_only"] != true))
    }

    pub fn permits_task(&self, task: &Value) -> bool {
        if let Some(op) = task["operation"].as_str() {
            op.parse().is_ok_and(|op| self.permits(op))
        } else {
            task["command"].is_string() && self.permits(Operation::Exec)
        }
    }
}
