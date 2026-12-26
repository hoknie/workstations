use crate::handlers::request::workspace::Input;
use anyhow::{Context, Result, ensure};
use infrastructure::storage::server::ActivityStore;
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;
use workspaces::Diagnostic;
use workspaces::Operation as Op;
use workspaces::SocketEvent;
use workspaces::Stage;

use super::{operation::Operation, state::State};

#[derive(Clone)]
pub(crate) struct Hub {
    state: Arc<Mutex<State>>,
    store: Option<ActivityStore>,
    events: broadcast::Sender<Value>,
    bindings: watch::Sender<()>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            state: Default::default(),
            store: None,
            events: broadcast::channel(512).0,
            bindings: watch::channel(()).0,
        }
    }
}

impl Hub {
    pub fn with_store(store: ActivityStore) -> Self {
        let logs = store.load().unwrap_or_else(|err| {
            eprintln!("Cannot restore activity logs: {err}");
            Default::default()
        });
        Self {
            store: Some(store),
            state: Arc::new(Mutex::new(State {
                logs: logs
                    .into_iter()
                    .map(|(mut summary, events)| {
                        Operation::include_stages(&mut summary, &events);
                        (summary, Arc::new(events))
                    })
                    .collect(),
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    pub fn watch_bindings(&self) -> watch::Receiver<()> {
        self.bindings.subscribe()
    }

    pub fn bindings_changed(&self) {
        self.bindings.send_replace(());
        // A different profile's placement can change without affecting the watched status.
        let _ = self
            .events
            .send(json!({"type":SocketEvent::BindingsChanged}));
    }

    pub fn admin_changed(&self, token_revision: Option<&str>) {
        let _ = self
            .events
            .send(json!({"type":SocketEvent::AdminChanged,"token_revision":token_revision}));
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
        let mut ready = json!({"type":SocketEvent::Ready});
        ready["activity"] = state.activity();
        ready["active"] = active.unwrap_or(Value::Null);
        ready["completed"] = completed.unwrap_or(Value::Null);
        (ready, self.events.subscribe())
    }

    pub fn activity_events(&self, id: &str) -> Value {
        let state = self.state.lock().unwrap();
        state
            .logs
            .iter()
            .find(|(summary, _)| summary["id"] == id)
            .map_or(Value::Null, |(_, events)| {
                Value::Array(events.as_ref().clone())
            })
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
            "type": SocketEvent::Started, "id": id, "requestId": request_id,
            "action": input.action, "names": input.names,
            "profile": profile, "nextProfile": input.next_profile,
        });
        if input.action == Op::Action {
            start["task"] = json!(input.task);
        }
        let _ = self.events.send(start.clone());
        state.current = Some(Operation {
            id,
            start,
            history: Arc::default(),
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
                op.start["action"].as_str().and_then(|s| s.parse().ok()),
                Some(Op::Up | Op::Switch | Op::Restart | Op::Action)
            ),
            Diagnostic::shutdown_not_cancellable()
        );
        op.cancel.store(true, Ordering::Release);
        Ok(())
    }

    pub fn progress(&self, resource: &str, stage: Stage, message: impl Into<Value>) {
        let mut state = self.state.lock().unwrap();
        let Some(op) = state.current.as_mut() else {
            return;
        };
        let msg = message.into();
        let event = json!({"type":SocketEvent::Progress,"id":op.id,"resource":resource,"stage":stage,"message":msg,
                "time":infrastructure::log_capture::utc_time()});
        Arc::make_mut(&mut op.history).push(event.clone());

        let _ = self.events.send(event);
    }

    pub fn finish(&self, result: &Result<Value>) {
        // Keep the operation busy until the archive is committed. No disk I/O
        // under the hub lock. Keep the command result out of the archive.
        let logs = {
            let state = self.state.lock().unwrap();
            let Some(op) = &state.current else { return };
            let mut logs = state.logs.clone();
            logs.push_front((op.summary(result), op.history.clone()));
            logs.truncate(ActivityStore::LIMIT);
            logs
        };
        if let Some(store) = &self.store
            && let Err(err) = store.save(&logs)
        {
            eprintln!("Cannot save activity logs: {err}");
        }
        let mut state = self.state.lock().unwrap();
        if let Some(op) = state.current.take() {
            let mut event = json!({"type":SocketEvent::Finished,"id":op.id,"action":op.start["action"],"cancelled":op.cancel.load(Ordering::Acquire) && result.is_err()});
            match result {
                Ok(data) => event["data"] = data.clone(),
                Err(e) => event["error"] = json!(Diagnostic::from_error(e)),
            }
            state.logs = logs;
            event["activity"] = state.activity();
            state.completed = Some((op, event.clone()));
            let _ = self.events.send(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_only_returns_events_for_recent_completed_ids() {
        let hub = Hub::default();
        let input: Input = serde_json::from_value(json!({"action":"up","names":["api"]})).unwrap();
        let mut ids = Vec::new();
        for index in 0..16 {
            hub.begin(&input, "", None).unwrap();
            let id = hub.subscribe(None).0["active"]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            hub.progress("api", Stage::Log, format!("run {index}"));
            assert!(hub.activity_events(&id).is_null());
            hub.finish(&Ok(json!({"output":"result only"})));
            ids.push(id);
        }
        let (ready, _) = hub.subscribe(None);
        let history = ready["activity"].as_array().unwrap();
        assert_eq!(history.len(), 15);
        assert_eq!(history[0]["id"], ids[15]);
        assert!(history[0]["finishedAt"].is_number());
        assert!(!ready.to_string().contains("result only"));
        assert!(!ready.to_string().contains("run 15"));
        assert!(hub.activity_events(&ids[0]).is_null());
        for (index, id) in ids.iter().enumerate().skip(1) {
            let events = hub.activity_events(id);
            assert_eq!(events[0]["message"], format!("run {index}"));
            assert!(events[0].get("output").is_none());
        }
    }

    #[test]
    fn reconnect_retains_switch_destination_and_cancel_target() {
        let hub = Hub::default();
        let input: Input = serde_json::from_value(json!({
            "action":"switch", "profile":"first", "next_profile":"second"
        }))
        .unwrap();
        let cancel = hub.begin(&input, "first", Some("request")).unwrap();
        hub.progress("api", Stage::Starting, json!(Diagnostic::starting()));
        hub.progress("api", Stage::Log, "boot");
        let (ready, _) = hub.subscribe(None);
        let active = &ready["active"];
        assert_eq!(active["profile"], "first");
        assert_eq!(active["nextProfile"], "second");
        assert_eq!(active["events"][1]["message"], "boot");
        hub.cancel(Some(active["id"].as_str().unwrap())).unwrap();
        assert!(cancel.load(Ordering::Acquire));
        hub.progress(
            "api",
            Stage::Cancelled,
            json!(Diagnostic::startup_cancelled()),
        );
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
