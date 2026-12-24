#[derive(Clone)]
pub struct Dependency {
    pub name: String,
    pub condition: String,
    pub optional: bool,
    pub when_env: std::collections::BTreeMap<String, String>,
}

impl Dependency {
    pub fn wait_condition(&self, readonly: bool) -> &str {
        if self.condition.is_empty() && !readonly {
            "started"
        } else {
            &self.condition
        }
    }

    pub fn satisfied(condition: &str, state: &str, health: &str) -> bool {
        match condition {
            "completed" => state == "exited",
            "healthy" => health == "healthy",
            "started" => state == "running",
            _ => state == "running" && matches!(health, "" | "healthy"),
        }
    }
}
