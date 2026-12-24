pub use super::dependency::Dependency;
use serde_json::Value;

pub struct Resource {
    pub binding: Option<crate::dto::selection::Binding>,
    pub name: String,
    pub kind: String,
    pub raw: Value,
    pub placement: super::placement::Placement,
    pub links: Vec<String>,
    pub dependencies: Vec<Dependency>,
}

impl Resource {
    pub fn permits(&self, action: &str) -> bool {
        let permissions = &self.placement.control["permissions"];
        if self.placement.remote || permissions[action] == false {
            return false;
        }
        if action == "logs" {
            return self.placement.method != "command";
        }
        if self.placement.readonly {
            return false;
        }
        let hook_allowed = |event: &str| {
            permissions["exec"] != false || self.placement.control["hooks"][event].is_null()
        };
        match action {
            "start" => hook_allowed("before_start") && hook_allowed("after_start"),
            "stop" => self.placement.method != "command" && hook_allowed("before_stop"),
            "restart" => self.permits("start") && self.permits("stop"),
            "exec" => true,
            _ => false,
        }
    }

    pub fn permits_remote(&self, doc: &Value, action: &str) -> bool {
        let control = &self.raw["control"];
        self.placement.control["permissions"][action] != false
            && (action == "logs"
                || (doc["scopes"]["registry"][&self.placement.scope]["read_only"] == false
                    && control["immutable"] != true
                    && control["read_only"] != true
                    && self.placement.control["immutable"] != true
                    && self.placement.control["read_only"] != true))
    }

    pub fn permits_task(&self, task: &Value) -> bool {
        if let Some(op) = task["operation"].as_str() {
            self.permits(op)
        } else {
            task["command"].is_string() && self.permits("exec")
        }
    }
}
