use crate::handlers::request::workspace::Input;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;
use workspaces::Diagnostic;

struct Operation {
    id: String,
    start: Value,
    history: VecDeque<Value>,
    prior: BTreeMap<String, Value>,
    cancel: Arc<AtomicBool>,
}

impl Operation {
    fn snapshot(&self) -> Value {
        let mut state = self.start.clone();
        let previous = self
            .prior
            .values()
            .chain(self.history.iter())
            .collect::<Vec<_>>();
        state["events"] = json!(previous);
        state
    }
}

#[derive(Default)]
struct State {
    current: Option<Operation>,
    completed: Option<(Operation, Value)>,
}

#[derive(Clone)]
pub(crate) struct Hub {
    state: Arc<Mutex<State>>,
    events: broadcast::Sender<Value>,
    bindings: watch::Sender<()>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            state: Default::default(),
            events: broadcast::channel(512).0,
            bindings: watch::channel(()).0,
        }
    }
}

impl Hub {
    pub fn watch_bindings(&self) -> watch::Receiver<()> {
        self.bindings.subscribe()
    }

    pub fn bindings_changed(&self) {
        self.bindings.send_replace(());
        // A different profile's placement can change without affecting the watched status.
        let _ = self.events.send(json!({"type":"bindings_changed"}));
    }

    pub fn admin_changed(&self, token_revision: Option<&str>) {
        let _ = self
            .events
            .send(json!({"type":"admin_changed","token_revision":token_revision}));
    }

    pub fn is_busy(&self) -> bool {
        self.state.lock().unwrap().current.is_some()
    }

    pub fn subscribe(&self, resume: Option<&str>) -> (Value, broadcast::Receiver<Value>) {
        let state = self.state.lock().unwrap();
        let active = state.current.as_ref().map(Operation::snapshot);
        let completed = state.completed.as_ref().and_then(|(op, result)| {
            if resume != Some(op.id.as_str()) {
                return None;
            }
            let mut snapshot = op.snapshot();
            snapshot["result"] = result.clone();
            Some(snapshot)
        });
        (
            json!({"type":"ready","active":active,"completed":completed}),
            self.events.subscribe(),
        )
    }

    pub fn begin(
        &self,
        input: &Input,
        profile: &str,
        request_id: Option<&str>,
    ) -> Result<Arc<AtomicBool>> {
        let mut state = self.state.lock().unwrap();
        ensure!(state.current.is_none(), Diagnostic::workstation_busy());
        let id = Uuid::new_v4().to_string();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut start = json!({
            "type": "started", "id": id, "requestId": request_id,
            "action": input.action, "names": input.names,
            "profile": profile, "nextProfile": input.next_profile,
        });
        if input.action == "action" {
            start["task"] = json!(input.task);
        }
        let _ = self.events.send(start.clone());
        state.current = Some(Operation {
            id,
            start,
            history: VecDeque::new(),
            prior: BTreeMap::new(),
            cancel: cancel.clone(),
        });
        Ok(cancel)
    }

    pub fn cancel(&self, id: Option<&str>) -> Result<()> {
        let state = self.state.lock().unwrap();
        let op = state
            .current
            .as_ref()
            .context(Diagnostic::no_active_operation())?;
        ensure!(
            id.is_none_or(|v| v == op.id),
            Diagnostic::operation_finished()
        );
        ensure!(
            matches!(
                op.start["action"].as_str(),
                Some("up" | "switch" | "restart" | "action")
            ),
            Diagnostic::shutdown_not_cancellable()
        );
        op.cancel.store(true, Ordering::Release);
        Ok(())
    }

    pub fn progress(&self, resource: &str, stage: &str, message: impl Into<Value>) {
        let mut state = self.state.lock().unwrap();
        let Some(op) = state.current.as_mut() else {
            return;
        };
        let msg = message.into();
        let event = json!({"type":"progress","id":op.id,"resource":resource,"stage":stage,"message":msg,
                "time":infrastructure::log_capture::utc_time()});
        if op.history.len() >= 400
            && let Some(old) = op.history.pop_front()
            && old["stage"] != "log"
        {
            op.prior
                .insert(old["resource"].as_str().unwrap_or_default().to_owned(), old);
        }
        op.history.push_back(event.clone());

        let _ = self.events.send(event);
    }

    pub fn finish(&self, result: &Result<Value>) {
        let mut state = self.state.lock().unwrap();
        if let Some(op) = state.current.take() {
            let mut event = json!({"type":"finished","id":op.id,"action":op.start["action"],"cancelled":op.cancel.load(Ordering::Acquire) && result.is_err()});
            match result {
                Ok(data) => event["data"] = data.clone(),
                Err(e) => event["error"] = json!(Diagnostic::from_error(e)),
            }
            state.completed = Some((op, event.clone()));
            let _ = self.events.send(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnect_retains_switch_destination_and_cancel_target() {
        let hub = Hub::default();
        let input: Input = serde_json::from_value(json!({
            "action":"switch", "profile":"first", "next_profile":"second"
        }))
        .unwrap();
        let cancel = hub.begin(&input, "first", Some("request")).unwrap();
        hub.progress("api", "starting", json!(Diagnostic::starting()));
        hub.progress("api", "log", "boot");
        let (ready, _) = hub.subscribe(None);
        let active = &ready["active"];
        assert_eq!(active["profile"], "first");
        assert_eq!(active["nextProfile"], "second");
        assert_eq!(active["events"][1]["message"], "boot");
        hub.cancel(Some(active["id"].as_str().unwrap())).unwrap();
        assert!(cancel.load(Ordering::Acquire));
        hub.progress("api", "cancelled", json!(Diagnostic::startup_cancelled()));
        hub.finish(&Err(Diagnostic::operation_cancelled().into()));
        for resume in [None, Some("unrelated")] {
            assert!(hub.subscribe(resume).0["completed"].is_null());
        }
        let (ready, _) = hub.subscribe(active["id"].as_str());
        assert!(ready["active"].is_null());
        assert_eq!(ready["completed"]["events"][2]["stage"], "cancelled");
        assert_eq!(ready["completed"]["result"]["cancelled"], true);
        assert_eq!(
            ready["completed"]["result"]["error"],
            json!({"code":"operation_cancelled","params":{}})
        );
        assert_eq!(
            ready["completed"]["events"][0]["message"]["code"],
            "starting"
        );
    }
}
