use super::batch::{Batch, Selection};
use crate::portal::PortalError;
use serde_json::{Value, json};
use std::sync::Arc;
use std::{collections::HashMap, sync::Mutex};
use workspaces::{Stage, strings, text};

#[derive(Default)]
pub(crate) struct OperationProgress {
    pub(in crate::portal) batches: Mutex<HashMap<String, Arc<Batch>>>,
    waits: Mutex<HashMap<String, HashMap<String, infrastructure::progress::Wait>>>,
    stages: Mutex<HashMap<String, HashMap<String, Stage>>>,
}

impl OperationProgress {
    pub(in crate::portal) fn wait(
        &self,
        id: &str,
        name: &str,
        wait: infrastructure::progress::Wait,
    ) {
        self.waits
            .lock()
            .unwrap()
            .entry(id.to_owned())
            .or_default()
            .insert(name.to_owned(), wait);
    }

    // Waits are live only. Implicit prerequisites need their own view grant.
    pub(in crate::portal) fn project_waits(&self, actor: &crate::portal::Actor, row: &mut Value) {
        row.as_object_mut().unwrap().remove("waits");
        let Some(mut waits) = self.waits.lock().unwrap().get(text(&row["id"])).cloned() else {
            return;
        };
        let workspace = text(&row["workspace"]);
        let profile = text(&row["profile"]);
        let visible = |name: &str| {
            if profile.is_empty() {
                actor.allowed_unprofiled(workspace, name, authorization::Action::View.as_ref())
            } else {
                actor.allowed(workspace, profile, name, authorization::Action::View)
            }
        };
        waits.retain(|name, wait| {
            wait.resources.retain(|id| visible(id));
            strings(&row["resources"]).any(|id| id == name) && visible(name)
        });
        if !waits.is_empty() {
            row["waits"] = json!(waits);
        }
    }

    pub(in crate::portal) fn record(&self, id: &str, resource: &str, stage: Stage) {
        if stage == Stage::Log {
            return;
        }
        if let Some(waits) = self.waits.lock().unwrap().get_mut(id) {
            waits.remove(resource);
        }
        if let Ok(mut jobs) = self.stages.lock() {
            jobs.entry(id.to_owned())
                .or_default()
                .insert(resource.to_owned(), stage);
        }
    }

    pub(in crate::portal) fn followup(
        &self,
        workspace: &str,
        input: &Value,
        meta: &Value,
        action: workspaces::Operation,
    ) -> anyhow::Result<Option<Selection>> {
        let parent = text(&input["batch_id"]);
        let Some(batch) = self.batches.lock().unwrap().get(parent).cloned() else {
            return Ok(None);
        };
        let jobs = self.stages.lock().unwrap();
        let stages = jobs.get(parent).ok_or(PortalError::Busy)?;
        anyhow::ensure!(batch.workspace == workspace, PortalError::Busy);
        let selected = batch.selection(meta, stages, action, input["no_deps"] == true)?;
        Ok(Some((batch, selected)))
    }

    // Only requested targets may appear in history. Dependencies may have separate grants.
    pub(in crate::portal) fn project(&self, row: &mut Value, finished: bool) {
        if finished {
            self.waits.lock().unwrap().remove(text(&row["id"]));
            self.batches.lock().unwrap().remove(text(&row["id"]));
        }
        let Ok(mut jobs) = self.stages.lock() else {
            return;
        };
        let id = text(&row["id"]);
        let Some(stages) = jobs.get(id) else { return };
        let visible: HashMap<_, _> = strings(&row["resources"])
            .filter_map(|name| stages.get(name).map(|stage| (name, *stage)))
            .collect();
        let progress = json!(visible);
        if finished {
            jobs.remove(id);
        }
        drop(jobs);
        row["progress"] = progress;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_details_respect_dependency_view_grants() {
        use authorization::AuthorizationRule;
        use infrastructure::progress::{Wait, WaitKind};
        let actor = crate::portal::Actor::with_rules(vec![
            AuthorizationRule::decode(&json!({"allow":["view"]})).unwrap(),
            AuthorizationRule::decode(
                &json!({"profile":"dev","resource":"secret","deny":["view"]}),
            )
            .unwrap(),
        ]);
        let tracker = OperationProgress::default();
        let mut row = json!({"workspace":"w","profile":"dev","resources":["api"],"id":"one"});
        tracker.wait(
            "one",
            "api",
            Wait {
                kind: WaitKind::Dependencies,
                resources: vec!["db".into(), "secret".into()],
                limit: None,
            },
        );
        tracker.project_waits(&actor, &mut row);
        assert_eq!(
            row["waits"],
            json!({"api":{"kind":"dependencies","resources":["db"]}})
        );
    }

    #[test]
    fn waits_are_live_and_cleared_when_work_starts() {
        use infrastructure::progress::{Wait, WaitKind};
        let tracker = OperationProgress::default();
        let actor = crate::portal::Actor::root();
        let mut row = json!({"id":"one","resources":["api"]});
        tracker.wait(
            "one",
            "api",
            Wait {
                kind: WaitKind::Slot,
                limit: Some(2),
                resources: vec![],
            },
        );
        tracker.project_waits(&actor, &mut row);
        assert_eq!(row["waits"]["api"], json!({"kind":"slot","limit":2}));
        tracker.record("one", "api", Stage::Starting);
        tracker.project_waits(&actor, &mut row);
        assert!(row.get("waits").is_none());
        tracker.project(&mut row, true);
        assert!(tracker.waits.lock().unwrap().is_empty());
    }

    #[test]
    fn last_stage_survives_logs_and_only_selected_resources_are_published() {
        let tracker = OperationProgress::default();
        let mut row = json!({"id":"one","resources":["web"]});
        tracker.record("one", "web", Stage::Stopping);
        tracker.record("one", "hidden", Stage::Starting);
        tracker.project(&mut row, false);
        assert_eq!(row["progress"], json!({"web":"stopping"}));
        tracker.record("one", "web", Stage::Running);
        tracker.record("one", "web", Stage::Log);
        tracker.project(&mut row, true);
        assert_eq!(row["progress"], json!({"web":"running"}));
        assert!(tracker.stages.lock().unwrap().is_empty());
    }
}
