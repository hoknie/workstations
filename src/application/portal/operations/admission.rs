use crate::portal::Caller;
use crate::portal::PortalError;
use crate::portal::{now, registry};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::OperationFailure;
use portal_domain::OperationStatus as Status;
use portal_domain::{OperationRequest, WorkspacePolicy};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use workspaces::text;

pub(in crate::portal) async fn revision(entry: &Value) -> Result<String> {
    let entry = entry.clone();
    infrastructure::portal::blocking(move || {
        let mut h = Sha256::new();
        h.update(serde_json::to_vec(&entry)?);
        if let Some(path) = entry["path"].as_str() {
            h.update(serde_json::to_vec(&::config::load(path.as_ref())?)?)
        }
        Ok(format!("{:x}", h.finalize()))
    })
    .await
}
pub(in crate::portal) fn operation_key(actor: &str, id: &str, request_id: &str) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(actor, id, request_id))?)
    ))
}

pub(crate) async fn submit(
    Caller {
        portal,
        actor,
        token,
    }: Caller<'_>,
    id: &str,
    input: &Value,
) -> Result<Value> {
    let entry = registry::entry(portal, actor, id).await?;
    let request = OperationRequest::decode(input)?;
    let action = request.action;
    let policy = WorkspacePolicy::decode(&entry, request.task);
    if let Err(error) = policy.validate(&request, actor.recent()) {
        portal
            .audit(actor, action, id, OperationFailure::AccessDenied)
            .await?;
        return Err(error);
    }
    let request_id = input["request_id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    ensure!(request_id.len() <= 128, "bad request id");
    let key = operation_key(&actor.id, id, &request_id)?;
    let fingerprint = format!("{:x}", Sha256::digest(serde_json::to_vec(input)?));
    if let Some(row) = portal.db.get(RecordKind::Operation, &key).await? {
        ensure!(
            row["fingerprint"] == fingerprint,
            PortalError::RequestConflict
        );
        return Ok(crate::portal::visibility::redact(actor, row));
    }
    let metadata = match portal.preflight_workspace(actor, &entry, input).await {
        Ok(metadata) => metadata,
        Err(error) => {
            let failure = classify(error);
            portal.audit(actor, action, id, failure).await?;
            let response = match failure {
                OperationFailure::AgentUnavailable | OperationFailure::StorageUnavailable => {
                    PortalError::WorkspaceUnavailable
                }
                OperationFailure::ConfigurationChanged => PortalError::RevisionConflict,
                _ => PortalError::PermissionDeniedOrInvalidSelection,
            };
            return Err(anyhow::Error::new(failure).context(response));
        }
    };
    let hash = revision(&entry).await?;
    if let Some(expected) = input.get("mcp_registration") {
        ensure!(expected == &hash, PortalError::RevisionConflict);
    }
    let mut scheduler = portal.scheduler.lock().await;
    if let Some(row) = portal.db.get(RecordKind::Operation, &key).await? {
        ensure!(
            row["fingerprint"] == fingerprint,
            PortalError::RequestConflict
        );
        return Ok(crate::portal::visibility::redact(actor, row));
    }
    let approval = policy.approval_required(action)
        || policy.approval_required(
            text(&metadata["operation"])
                .parse()
                .context("invalid resolved operation")?,
        );
    let parallel = if input["batch_id"].is_string() && !approval {
        portal
            .lifecycle
            .progress
            .followup(id, input, &metadata, action)?
    } else {
        None
    };
    if let Some((_, names)) = &parallel {
        ensure!(
            scheduler
                .get(id)
                .is_some_and(|queue| queue.available(names)),
            PortalError::Busy
        );
    }
    let order = match scheduler.reserve(id, input["queue"] == true || parallel.is_some()) {
        Ok(order) => order,
        Err(error) => {
            drop(scheduler);
            portal
                .audit(
                    actor,
                    action,
                    id,
                    crate::portal::audit_outcome::AuditOutcome::Denied,
                )
                .await?;
            return Err(error);
        }
    };
    let state = if approval {
        Status::AwaitingApproval
    } else {
        Status::Pending
    };
    let created = now();
    let row = json!({"id":key,"workspace":id,"actor":actor.id,"action":action,"resource":input["resource"],"task":input["task"],"profile":metadata["profile"],"resources":metadata["resources"],"operation":metadata["operation"],"status":state,"order":order,"created":created,"updated":created,"fingerprint":fingerprint,"revision":hash});
    portal
        .audit(actor, action, id, &format!("requested/{key}"))
        .await?;
    ensure!(
        portal.db.insert(RecordKind::Operation, &key, &row).await?,
        PortalError::RequestConflict
    );
    let mut command = input.clone();
    command["expected_revision"] = metadata["revision"].clone();
    command["expected_profile"] = metadata["profile"].clone();
    command["operation_id"] = json!(key);

    scheduler.set(id, order, state);
    if let Some(selection) = parallel {
        scheduler.queue_mut(id).attach(order, selection);
    }
    drop(scheduler);
    let _ = portal.lifecycle.events.send(());
    tokio::spawn(super::runner::run(
        portal.clone(),
        super::job::Job {
            key,
            token: token.to_owned(),
            command,
            workspace: id.to_string(),
            order,
            created,
        },
    ));
    Ok(crate::portal::visibility::redact(actor, row))
}
pub(crate) async fn bulk(
    Caller {
        portal,
        actor,
        token,
    }: Caller<'_>,
    input: &Value,
) -> Result<Value> {
    ensure!(
        input["confirm"] == "BULK"
            && actor.recent()
            && text(&input["action"])
                .parse::<workspaces::Operation>()
                .is_ok_and(workspaces::Operation::is_stack),
        "confirm bulk operation"
    );
    use portal_domain::BulkStrategy;
    let strategy = match input.get("strategy") {
        None => BulkStrategy::Continue,
        Some(value) => text(value)
            .parse::<BulkStrategy>()
            .context("invalid bulk strategy")?,
    };
    let ids = input["workspaces"].as_array().context("missing targets")?;
    ensure!(!ids.is_empty() && ids.len() <= 100, "invalid selection");
    let mut plans = vec![];
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        let id = id.as_str().context("invalid target")?;
        ensure!(seen.insert(id), "duplicate target");
        let entry = registry::entry(portal, actor, id).await?;
        ensure!(
            entry["bulk"] != false && entry["criticality"] != portal_domain::Risk::High.as_ref(),
            "bulk operation restricted"
        );
        let command = json!({"confirm":entry["name"],"action":input["action"],"queue":input["queue"],"request_id":input["request_id"]});
        portal.preflight_workspace(actor, &entry, &command).await?;
        plans.push((id, command));
    }
    let mut rows = vec![];
    for (id, command) in plans {
        let mut row = submit(
            Caller {
                portal,
                actor,
                token,
            },
            id,
            &command,
        )
        .await
        .unwrap_or_else(|_| json!({"workspace":id,"status":Status::Failed}));
        if strategy == BulkStrategy::Stop {
            while matches!(
                text(&row["status"]).parse(),
                Ok(Status::Pending | Status::Running)
            ) {
                let signal = portal
                    .scheduler
                    .lock()
                    .await
                    .get(id)
                    .map(|queue| queue.subscribe());
                if let Some(mut signal) = signal {
                    let latest = portal
                        .db
                        .get(RecordKind::Operation, text(&row["id"]))
                        .await?
                        .context("unknown outcome")?;
                    if portal_domain::active(&latest["status"]) {
                        let _ = tokio::time::timeout(
                            std::time::Duration::from_secs(300),
                            signal.changed(),
                        )
                        .await
                        .context("unknown outcome")?;
                    }
                }
                row = portal
                    .db
                    .get(RecordKind::Operation, text(&row["id"]))
                    .await?
                    .context("unknown outcome")?;
            }
            let ok = row["status"] == Status::Succeeded.as_ref();
            rows.push(crate::portal::visibility::redact(actor, row));
            if !ok {
                break;
            }
        } else {
            rows.push(row)
        }
    }
    Ok(json!(rows))
}

pub(super) fn classify(error: anyhow::Error) -> OperationFailure {
    if let Some(failure) = error.downcast_ref::<OperationFailure>() {
        return *failure;
    }
    if error.is::<reqwest::Error>() {
        return OperationFailure::AgentUnavailable;
    }
    if error.is::<PortalError>() {
        return OperationFailure::AccessDenied;
    }
    OperationFailure::InvalidSelection
}
