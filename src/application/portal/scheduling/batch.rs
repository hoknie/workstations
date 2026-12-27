use crate::portal::PortalError;
use anyhow::{Result, ensure};
use infrastructure::providers::application_state::ApplicationState;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    sync::Mutex,
};
use workspaces::{Operation as Op, Stage, storage::selection::SelectionStore, text};

pub(in crate::portal) type Selection = (std::sync::Arc<Batch>, HashSet<String>);

// The last participant releases the CLI lock, even if the batch finishes first.
pub(in crate::portal) struct Batch {
    guard: File,
    path: std::path::PathBuf,
    pub(super) workspace: String,
    revision: String,
    action: Op,
    dependencies: HashMap<String, HashSet<String>>,
    ownership: Mutex<(HashSet<String>, bool)>,
}

impl Batch {
    pub fn new(
        guard: File,
        station: &ApplicationState,
        super::plan::Plan {
            workspace,
            revision,
            action,
            names,
        }: super::plan::Plan<'_>,
    ) -> Result<Self> {
        let ws = station.store.load()?.resolve_workspace(
            &station.config,
            &station.profile,
            station.mode,
        )?;
        let mut dependencies = HashMap::new();
        for name in names {
            let order = ws.order(std::slice::from_ref(name))?;
            dependencies.insert(name.clone(), order.into_iter().collect());
        }
        Ok(Self {
            guard,
            path: station.paths.config.clone(),
            workspace: workspace.to_owned(),
            revision: revision.to_owned(),
            action,
            dependencies,
            ownership: Mutex::default(),
        })
    }

    pub fn selection(
        &self,
        meta: &Value,
        stages: &HashMap<String, Stage>,
        action: Op,
        standalone: bool,
    ) -> Result<HashSet<String>> {
        ensure!(
            meta["revision"] == self.revision
                && matches!(action, Op::Start | Op::Restart | Op::Stop),
            PortalError::Busy
        );
        let name = text(&meta["resources"][0]);
        ensure!(
            meta["resources"].as_array().is_some_and(|v| v.len() == 1)
                && self.dependencies.contains_key(name),
            PortalError::Busy
        );
        let finished = |id: &str| match stages.get(id) {
            Some(Stage::Stopped) => self.action == Op::Stop,
            Some(Stage::Running | Stage::Done) => self.action != Op::Stop,
            _ => false,
        };
        ensure!(finished(name), PortalError::Busy);
        let selected = if action == Op::Stop || standalone {
            HashSet::from([name.to_owned()])
        } else {
            self.dependencies[name].clone()
        };
        for (other, deps) in &self.dependencies {
            if !finished(other) {
                ensure!(
                    !selected.contains(other)
                        && (self.action == Op::Stop || selected.is_disjoint(deps)),
                    PortalError::Busy
                );
            }
        }
        Ok(selected)
    }

    // Cancellation and a new command must never both own cleanup of a process.
    pub fn join(&self, station: &ApplicationState, names: &HashSet<String>) -> Result<File> {
        ensure!(station.paths.config == self.path, PortalError::Busy);
        let guard = self.guard.try_clone()?;
        let mut ownership = self.ownership.lock().unwrap();
        ensure!(!ownership.1, PortalError::Busy);
        ownership.0.extend(names.iter().cloned());
        Ok(guard)
    }
    pub fn owns(&self, name: &str) -> bool {
        let mut ownership = self.ownership.lock().unwrap();
        ownership.1 = true;
        !ownership.0.contains(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_finished_independent_targets_can_share_a_batch() -> Result<()> {
        let mut batch = Batch {
            guard: File::open("Cargo.toml")?,
            path: Default::default(),
            workspace: "one".into(),
            revision: "v1".into(),
            action: Op::Restart,
            dependencies: HashMap::from([
                ("db".into(), HashSet::from(["db".into()])),
                ("api".into(), HashSet::from(["db".into(), "api".into()])),
                ("web".into(), HashSet::from(["web".into()])),
            ]),
            ownership: Mutex::default(),
        };
        let stages = HashMap::from([
            ("db".into(), Stage::Running),
            ("api".into(), Stage::Stopped),
            ("web".into(), Stage::Running),
        ]);
        let meta = |id| json!({"revision":"v1","resources":[id]});
        for id in ["api", "db", "other"] {
            assert!(
                batch
                    .selection(&meta(id), &stages, Op::Stop, false)
                    .is_err()
            );
        }
        assert!(
            batch
                .selection(
                    &json!({"revision":"changed","resources":["web"]}),
                    &stages,
                    Op::Stop,
                    false
                )
                .is_err()
        );
        assert!(
            batch
                .selection(&meta("web"), &stages, Op::ForceStop, false)
                .is_err()
        );
        let names = batch.selection(&meta("web"), &stages, Op::Stop, false)?;
        assert_eq!(names, HashSet::from(["web".to_string()]));
        batch.action = Op::Stop;
        assert!(
            batch
                .selection(&meta("api"), &stages, Op::Start, false)
                .is_err()
        );
        assert!(
            batch
                .selection(&meta("api"), &stages, Op::Start, true)
                .is_ok()
        );
        Ok(())
    }
}
