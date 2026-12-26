use crate::portal::PortalError;
use crate::portal::audit_outcome::AuditOutcome;
use crate::portal::{Actor, Portal, engine, now, registry};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::OperationStatus as Status;
use portal_domain::{active, approval_required, validate_request};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use workspaces::text;

pub(super) fn revision(entry: &Value) -> Result<String> {
    let mut h = Sha256::new();
    h.update(serde_json::to_vec(entry)?);
    if let Some(path) = entry["path"].as_str() {
        h.update(serde_json::to_vec(&::config::load(path.as_ref())?)?)
    }
    Ok(format!("{:x}", h.finalize()))
}
pub(crate) async fn submit(
    p: &Portal,
    a: &Actor,
    token: &str,
    id: &str,
    q: &Value,
) -> Result<Value> {
    let e = registry::entry(p, a, id).await?;
    let action = text(&q["action"]);
    validate_request(&e, q, a.recent())?;
    let req = q["request_id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    ensure!(req.len() <= 128, "bad request id");
    let key = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&a.id, id, &req))?)
    );
    let fingerprint = format!("{:x}", Sha256::digest(serde_json::to_vec(q)?));
    if let Some(row) = p.db.get(RecordKind::Operation, &key).await? {
        ensure!(
            row["fingerprint"] == fingerprint,
            PortalError::RequestConflict
        );
        return Ok(super::actions::redact(a, row));
    }
    let Ok(meta) = engine::preflight(p, a, &e, q).await else {
        p.audit(a, action, id, AuditOutcome::Denied).await?;
        anyhow::bail!(PortalError::PermissionDeniedOrInvalidSelection)
    };
    let hash = revision(&e)?;
    let _lock = p.admission.lock().await;
    if let Some(row) = p.db.get(RecordKind::Operation, &key).await? {
        ensure!(
            row["fingerprint"] == fingerprint,
            PortalError::RequestConflict
        );
        return Ok(super::actions::redact(a, row));
    }
    let all = p.db.list(RecordKind::Operation).await?;
    let busy = all.iter().any(|o| {
        o["workspace"] == id
            && active(&o["status"])
            && o["status"] != Status::AwaitingApproval.as_ref()
    });
    ensure!(!busy || q["queue"] == true, PortalError::Busy);
    let state = if approval_required(&e, q)
        || approval_required(&e, &json!({"action":meta["operation"]}))
    {
        Status::AwaitingApproval
    } else {
        Status::Pending
    };
    let order = all
        .iter()
        .filter_map(|o| o["order"].as_u64())
        .max()
        .unwrap_or(0)
        + 1;
    let row = json!({"id":key,"workspace":id,"actor":a.id,"action":action,"resource":q["resource"],"task":q["task"],"profile":meta["profile"],"resources":meta["resources"],"operation":meta["operation"],"status":state,"order":order,"created":now(),"updated":now(),"fingerprint":fingerprint,"revision":hash});
    p.audit(a, action, id, &format!("requested/{key}")).await?;
    ensure!(
        p.db.insert(RecordKind::Operation, &key, &row).await?,
        PortalError::RequestConflict
    );
    let mut cmd = q.clone();
    cmd["expected_revision"] = meta["revision"].clone();
    cmd["expected_profile"] = meta["profile"].clone();
    cmd["operation_id"] = json!(key);

    drop(_lock);
    tokio::spawn(super::runner::run(p.clone(), key, token.to_owned(), cmd));
    Ok(super::actions::redact(a, row))
}
pub(crate) async fn bulk(p: &Portal, a: &Actor, token: &str, q: &Value) -> Result<Value> {
    ensure!(
        q["confirm"] == "BULK"
            && a.recent()
            && text(&q["action"])
                .parse::<workspaces::Operation>()
                .is_ok_and(workspaces::Operation::is_stack),
        "confirm bulk operation"
    );
    use portal_domain::BulkStrategy;
    let strategy = match q.get("strategy") {
        None => BulkStrategy::Continue,
        Some(value) => text(value)
            .parse::<BulkStrategy>()
            .context("invalid bulk strategy")?,
    };
    let ids = q["workspaces"].as_array().context("missing targets")?;
    ensure!(!ids.is_empty() && ids.len() <= 100, "invalid selection");
    let mut plans = vec![];
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        let id = id.as_str().context("invalid target")?;
        ensure!(seen.insert(id), "duplicate target");
        let e = registry::entry(p, a, id).await?;
        ensure!(
            e["bulk"] != false && e["criticality"] != portal_domain::Risk::High.as_ref(),
            "bulk operation restricted"
        );
        let cmd = json!({"confirm":e["name"],"action":q["action"],"queue":q["queue"],"request_id":q["request_id"]});
        engine::preflight(p, a, &e, &cmd).await?;
        plans.push((id, cmd));
    }
    let mut rows = vec![];
    for (id, cmd) in plans {
        let mut row = submit(p, a, token, id, &cmd)
            .await
            .unwrap_or_else(|_| json!({"workspace":id,"status":Status::Failed}));
        if strategy == BulkStrategy::Stop {
            while matches!(
                text(&row["status"]).parse(),
                Ok(Status::Pending | Status::Running)
            ) {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                row =
                    p.db.get(RecordKind::Operation, text(&row["id"]))
                        .await?
                        .context("unknown outcome")?;
            }
            let ok = row["status"] == Status::Succeeded.as_ref();
            rows.push(super::actions::redact(a, row));
            if !ok {
                break;
            }
        } else {
            rows.push(row)
        }
    }
    Ok(json!(rows))
}
