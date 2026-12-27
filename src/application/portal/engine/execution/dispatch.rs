use super::super::cancellation::Cancellation;
use super::super::{connections, local};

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
        self.dispatch_workspace(actor, entry, request, true).await
    }
    pub(in crate::portal) async fn execute_workspace(
        &self,
        actor: &Actor,
        entry: &Value,
        request: &Value,
    ) -> Result<Value> {
        self.dispatch_workspace(actor, entry, request, false).await
    }
    async fn dispatch_workspace(
        &self,
        actor: &Actor,
        entry: &Value,
        request: &Value,
        validate_only: bool,
    ) -> Result<Value> {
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
        let read = if action == Op::Status {
            Op::Status
        } else {
            Op::Describe
        };
        let mut data = if reverse {
            connections::request(self, id, json!({"action":read})).await?
        } else {
            let local_entry = entry.clone();
            infrastructure::portal::blocking(move || local::read(&local_entry, read)).await?
        };
        if action == Op::Status {
            actor.project_workspace(id, &mut data, false)?;
            return Ok(data);
        }
        let command = actor.authorize_command(id, request, &data)?;
        if validate_only {
            return Ok(
                json!({"profile":command["profile"],"revision":command["revision"], "resources":command["resources"],"operation":command["operation"]}),
            );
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
            tokio::task::spawn_blocking(move || {
                let token = Arc::new(AtomicBool::new(false));
                let stop = token.clone();
                let _guard = oid.as_deref().and_then(|id| {
                    Cancellation::register(id, move || {
                        stop.store(true, Ordering::Release);
                        true
                    })
                });
                progress::with(token, |_, _, _| {}, || local::perform(&entry, &payload))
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
