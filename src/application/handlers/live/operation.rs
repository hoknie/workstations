use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
use std::time::{SystemTime, UNIX_EPOCH};
use workspaces::Stage;

pub(super) struct Operation {
    pub(super) id: String,
    pub(super) start: Value,
    pub(super) history: Arc<Vec<Value>>,
    pub(super) cancel: Arc<AtomicBool>,
}

impl Operation {
    pub(super) fn summary(&self, result: &anyhow::Result<Value>) -> Value {
        let mut summary = json!({
            "id": self.id, "action": self.start["action"], "names": self.start["names"],
            "profile": self.start["profile"], "nextProfile": self.start["nextProfile"],
            "task": self.start["task"],
            "finishedAt": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
            "cancelled": result.is_err() && self.cancel.load(std::sync::atomic::Ordering::Acquire),
            "error": result.as_ref().err().map(workspaces::Diagnostic::from_error)
        });
        Self::include_stages(&mut summary, &self.history);
        summary
    }

    pub(super) fn include_stages(summary: &mut Value, history: &[Value]) {
        let mut stages = serde_json::Map::new();
        for event in history.iter().filter(|e| e["stage"] != Stage::Log.as_ref()) {
            if let Some(resource) = event["resource"].as_str() {
                stages.insert(
                    resource.to_owned(),
                    json!({"resource":resource,"stage":event["stage"]}),
                );
            }
        }
        if summary["legacy"] == true {
            summary["names"] = json!(stages.keys().collect::<Vec<_>>());
            summary["cancelled"] = json!(
                stages
                    .values()
                    .any(|e| e["stage"] == Stage::Cancelled.as_ref())
            );
            if let Some(failed) = history
                .iter()
                .rev()
                .find(|e| e["stage"] == Stage::Failed.as_ref())
            {
                summary["error"] = failed["message"].clone();
            }
        }
        summary["events"] = Value::Array(stages.into_iter().map(|(_, event)| event).collect());
    }

    pub(super) fn snapshot(&self) -> Value {
        let mut state = self.start.clone();
        state["events"] = Value::Array(self.history.as_ref().clone());
        state
    }
}
