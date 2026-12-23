use serde_json::Value;
#[derive(Clone)]
pub struct Dependency {
    pub name: String,
    pub condition: String,
    pub optional: bool,
    pub when_env: std::collections::BTreeMap<String, String>,
}
pub struct Resource {
    pub binding: Option<crate::dto::selection::Binding>,
    pub name: String,
    pub kind: String,
    pub raw: Value,
    pub profile_scope: String,
    pub profile_method: Option<String>,
    pub scope: String,
    pub method: String,
    pub control: Value,
    pub remote: bool,
    pub readonly: bool,
    pub dependencies: Vec<Dependency>,
}

impl Resource {
    pub fn permits(&self, action: &str) -> bool {
        let permissions = &self.control["permissions"];
        if self.remote || permissions[action] == false {
            return false;
        }
        if action == "logs" {
            return self.method != "command";
        }
        if self.readonly {
            return false;
        }
        let hook_allowed =
            |event: &str| permissions["exec"] != false || self.control["hooks"][event].is_null();
        match action {
            "start" => hook_allowed("before_start") && hook_allowed("after_start"),
            "stop" => self.method != "command" && hook_allowed("before_stop"),
            "restart" => self.permits("start") && self.permits("stop"),
            "exec" => true,
            _ => false,
        }
    }
}
