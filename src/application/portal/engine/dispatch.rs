use super::cancellation::Cancellation;
use super::{
    super::{Actor, Portal},
    commands, connections, local, projection, remote,
};
use anyhow::{Context, Result, ensure};
use infrastructure::progress;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use workspaces::Operation as Op;
use workspaces::text;

pub(crate) fn cancel(operation_id: &str) -> bool {
    Cancellation::cancel(operation_id)
}

pub(crate) async fn preflight(
    p: &Portal,
    actor: &Actor,
    entry: &Value,
    request: &Value,
) -> Result<Value> {
    dispatch(p, actor, entry, request, true).await
}

pub(crate) async fn execute(
    p: &Portal,
    actor: &Actor,
    entry: &Value,
    request: &Value,
) -> Result<Value> {
    dispatch(p, actor, entry, request, false).await
}

async fn dispatch(
    p: &Portal,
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
        return remote::request(p, actor, entry, request, validate_only).await;
    }
    let read = if action == Op::Status {
        Op::Status
    } else {
        Op::Describe
    };
    let mut data = if reverse {
        connections::request(p, id, json!({"action":read})).await?
    } else {
        let local_entry = entry.clone();
        tokio::task::spawn_blocking(move || local::read(&local_entry, read)).await??
    };
    if action == Op::Status {
        projection::visible(actor, id, &mut data, false)?;
        return Ok(data);
    }
    let command = commands::authorize(actor, id, request, &data)?;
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
        connections::request(p, id, payload).await?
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
                super::target::allowed(
                    actor,
                    id,
                    profile,
                    text(&row["name"]),
                    Op::Placement.as_ref(),
                )
            })
            .collect::<Vec<_>>();
        return Ok(json!({"profile":profile,"resources":rows}));
    }
    if !matches!(action, Op::Logs | Op::Variables | Op::Runtime) {
        result = projection::limit_output(actor, id, &command, result);
    }
    Ok(result)
}
