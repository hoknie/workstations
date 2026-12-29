use super::super::cancellation::Cancellation;
use super::super::{connections, local};

use super::{mode::Mode, tracked::Tracked};
use crate::portal::{Actor, Portal};

use anyhow::{Context, Result, ensure};
use authorization::AuthorizationTarget;
use infrastructure::progress;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use workspaces::Operation as Op;
use workspaces::text;

impl Portal {
    pub(in crate::portal) async fn preflight_workspace(
        &self,
        actor: &Actor,
        entry: &Value,
        request: &Value,
    ) -> Result<Value> {
        self.dispatch_workspace(actor, entry, request, Mode::Validate)
            .await
    }
    pub(in crate::portal) async fn execute_workspace(
        &self,
        actor: &Actor,
        entry: &Value,
        request: &Value,
    ) -> Result<Value> {
        self.dispatch_workspace(actor, entry, request, Mode::Execute(None))
            .await
    }
    pub(in crate::portal) async fn dispatch_workspace(
        &self,
        actor: &Actor,
        entry: &Value,
        request: &Value,
        mode: Mode,
    ) -> Result<Value> {
        let validate_only = matches!(mode, Mode::Validate);
        let id = entry["id"].as_str().context("missing workspace")?;
        ensure!(!id.is_empty() && actor.visible(id), "access denied");
        let action = text(&request["action"])
            .parse::<Op>()
            .map_err(|_| anyhow::anyhow!("unsupported workspace operation"))?;
        let reverse = entry["reverse"] == true;
        if !reverse && entry["url"].is_string() {
            return self
                .request_peer(actor, entry, request, validate_only)
                .await;
        }
        let read = if matches!(action, Op::Status | Op::Layout) {
            action
        } else {
            Op::Describe
        };
        let mut data = if reverse {
            connections::request(self, id, json!({"action":read})).await?
        } else {
            let local_entry = entry.clone();
            if let Mode::Stream(tx) = &mode {
                ensure!(action == Op::Status, "expected status");
                let tx = tx.clone();
                let viewer = actor.clone();
                let key = id.to_owned();
                infrastructure::portal::blocking(move || {
                    local::read_with_updates(
                        &local_entry,
                        read,
                        Some(&|mut snapshot| {
                            if viewer.project_workspace(&key, &mut snapshot, false).is_ok() {
                                let _ = tx.blocking_send(Ok(json!({"partial":snapshot})));
                            }
                        }),
                    )
                })
                .await?
            } else {
                infrastructure::portal::blocking(move || local::read(&local_entry, read)).await?
            }
        };
        if matches!(action, Op::Status | Op::Layout) {
            actor.project_workspace(id, &mut data, false)?;
            return Ok(data);
        }
        let mut command = actor.authorize_command(id, request, &data)?;
        let Mode::Execute(batch) = mode else {
            return Ok(
                json!({"profile":command["profile"],"revision":command["revision"], "resources":command["resources"],"operation":command["operation"]}),
            );
        };
        // Only Portal settings may set the execution limit, never the browser request.
        if action.is_stack() || action == Op::Action {
            let settings = self.effective().await?;
            if let Some(limit) = settings.get("max_parallel_operations") {
                command["max_parallel_operations"] = limit.clone();
            }
        }
        let oid = request["operation_id"]
            .as_str()
            .filter(|_| {
                !matches!(
                    action,
                    Op::Placement | Op::Logs | Op::Variables | Op::Runtime
                )
            })
            .map(String::from);
        let mut result = if reverse {
            let mut payload = command.clone();
            if let Some(key) = oid {
                payload["operation_id"] = json!(key);
            }
            connections::request(self, id, payload).await?
        } else {
            let entry = entry.clone();
            let payload = command.clone();
            let tracker = self.lifecycle.progress.clone();
            tokio::task::spawn_blocking(move || {
                let token = Arc::new(AtomicBool::new(false));
                let stop = token.clone();
                let _guard = oid.as_deref().and_then(|id| {
                    Cancellation::register(id, move || {
                        stop.store(true, Ordering::Release);
                        true
                    })
                });
                let live = tracker.clone();
                let operation = oid.clone();
                progress::with(
                    token,
                    move |name, stage, _| {
                        if let Some(id) = oid.as_deref() {
                            tracker.record(id, name, stage);
                        }
                    },
                    || {
                        if let Some(key) = operation.clone() {
                            let waits = live.clone();
                            progress::observe_wait(move |name, wait| waits.wait(&key, name, wait));
                        }
                        local::perform_tracked(
                            &entry,
                            &payload,
                            operation.as_deref().map(|id| Tracked {
                                id,
                                tracker: &live,
                                batch,
                            }),
                        )
                    },
                )
            })
            .await??
        };
        if action == Op::Placement {
            let profile = text(&command["next_profile"]);
            ensure!(result["profile"] == profile, "placement profile changed");
            let rows = result["resources"]
                .as_array()
                .context("invalid placement")?
                .iter()
                .filter(|row| {
                    super::super::target::allowed(
                        actor,
                        AuthorizationTarget {
                            workspace: id,
                            profile,
                            resource: text(&row["name"]),
                        },
                        Op::Placement.as_ref(),
                    )
                })
                .collect::<Vec<_>>();
            return Ok(json!({"profile":profile,"resources":rows}));
        }
        if !matches!(action, Op::Logs | Op::Variables | Op::Runtime) {
            result = actor.limit_output(id, &command, result);
        }
        Ok(result)
    }
}
