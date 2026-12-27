use super::startup_target::StartupTarget;
use portal_domain::OperationStatus;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use workspaces::{Health, Operation, ResourceState, strings, text};

#[derive(Default)]
pub(in crate::portal) struct Startup {
    targets: HashMap<String, HashMap<String, StartupTarget>>,
}

impl Startup {
    pub(in crate::portal) fn begin(&mut self, workspace: &str, order: u64, row: &Value) {
        let Ok(action) = text(&row["operation"]).parse::<Operation>() else {
            return;
        };
        let targets = self.targets.entry(workspace.to_owned()).or_default();
        for name in strings(&row["resources"]) {
            match action {
                Operation::Start | Operation::Restart => {
                    targets.insert(
                        name.to_owned(),
                        StartupTarget {
                            order,
                            profile: text(&row["profile"]).to_owned(),
                            deadline: None,
                        },
                    );
                }
                Operation::Stop | Operation::ForceStop => {
                    targets.remove(name);
                }
                _ => {}
            }
        }
    }

    pub(super) fn finish(&mut self, workspace: &str, order: u64, status: OperationStatus) {
        let now = Instant::now();
        self.targets.retain(|id, targets| {
            targets.retain(|_, target| {
                if id == workspace && target.order == order {
                    if status != OperationStatus::Succeeded {
                        return false;
                    }
                    // A process may be spawned without waiting for its HTTP listener.
                    target.deadline = Some(now + Duration::from_secs(30));
                }
                target.deadline.is_none_or(|end| end > now)
            });
            !targets.is_empty()
        });
    }

    pub(in crate::portal) fn project(&mut self, workspace: &str, snapshot: &mut Value) {
        let Some(targets) = self.targets.get_mut(workspace) else {
            return;
        };
        let profile = text(&snapshot["profile"]).to_owned();
        let Some(rows) = snapshot["services"].as_array_mut() else {
            return;
        };
        let now = Instant::now();
        for row in rows {
            let name = text(&row["name"]);
            let Some(target) = targets.get(name) else {
                continue;
            };
            if profile != target.profile {
                continue;
            }
            let deadline = target.deadline;
            if deadline.is_some_and(|end| end <= now)
                || (deadline.is_some()
                    && (row["health"] == Health::Healthy.as_ref()
                        || row["state"] != ResourceState::Running.as_ref()))
            {
                targets.remove(name);
            } else if row["state"] == ResourceState::Running.as_ref()
                && row["health"] == Health::Unhealthy.as_ref()
            {
                row["health"] = json!(Health::Starting);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_running_launch_targets_get_a_bounded_readiness_window() {
        let mut startup = Startup::default();
        let job = json!({"operation":"start","resources":["web"],"profile":"dev"});
        let snapshot = json!({"profile":"dev","services":[
            {"name":"web","state":"running","health":"unhealthy"},
            {"name":"db","state":"running","health":"unhealthy"}
        ]});
        let check = |startup: &mut Startup, expected: Health| {
            let mut view = snapshot.clone();
            startup.project("one", &mut view);
            assert_eq!(view["services"][0]["health"], expected.as_ref());
            assert_eq!(view["services"][1]["health"], "unhealthy");
        };
        startup.begin("one", 1, &job);
        check(&mut startup, Health::Starting);
        startup.finish("one", 1, OperationStatus::Failed);
        check(&mut startup, Health::Unhealthy);
        startup.begin("one", 2, &job);
        startup.finish("one", 2, OperationStatus::Succeeded);
        check(&mut startup, Health::Starting);
        let mut ready = snapshot.clone();
        ready["services"][0]["health"] = json!(Health::Healthy);
        startup.project("one", &mut ready);
        check(&mut startup, Health::Unhealthy);
        startup.begin("one", 3, &job);
        startup.finish("one", 3, OperationStatus::Succeeded);
        startup
            .targets
            .get_mut("one")
            .unwrap()
            .get_mut("web")
            .unwrap()
            .deadline = Some(Instant::now());
        check(&mut startup, Health::Unhealthy);
    }
}
