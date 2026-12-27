use crate::{Health, Readiness, ResourceState};
#[derive(Clone)]
pub struct Dependency {
    pub name: String,
    pub condition: Readiness,
    pub optional: bool,
    pub when_env: std::collections::BTreeMap<String, String>,
}

impl Dependency {
    pub fn wait_condition(&self, readonly: bool) -> Readiness {
        match self.condition {
            Readiness::Default if !readonly => Readiness::Started,
            other => other,
        }
    }
    pub fn satisfied(condition: Readiness, state: ResourceState, health: Health) -> bool {
        match condition {
            Readiness::Completed => state == ResourceState::Exited,
            Readiness::Healthy => health == Health::Healthy,
            Readiness::Started => state == ResourceState::Running,
            Readiness::Default | Readiness::Available => {
                state == ResourceState::Running
                    && matches!(health, Health::Unchecked | Health::Healthy)
            }
        }
    }
}
