#[derive(Clone)]
pub struct Dependency {
    pub name: String,
    pub condition: String,
    pub optional: bool,
    pub when_env: std::collections::BTreeMap<String, String>,
}
