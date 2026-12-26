use crate::portal::audit_event::AuditEvent;
use crate::portal::{Portal, access, engine, history, now, registry};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::OperationStatus as Status;
use serde_json::{Value, json};
use workspaces::text;

pub(super) async fn run(p: Portal, key: String, token: String, cmd: Value) {
    if process(&p, &key, &token, &cmd).await.is_err() {
        let _lock = p.admission.lock().await;
        if let Ok(Some(mut row)) = p.db.get(RecordKind::Operation, &key).await
            && portal_domain::active(&row["status"])
        {
            row["status"] = json!(if row["status"] == Status::Running.as_ref() {
                Status::Unknown
            } else {
                Status::Failed
            });
            row["updated"] = json!(now());
            row["error"] = json!("Operation expired, changed or unavailable");
            let _ = p.db.put(RecordKind::Operation, &key, &row).await;
            let _ = p
                .audit(
                    &super::super::Actor::root(),
                    AuditEvent::Operation,
                    &key,
                    text(&row["status"]),
                )
                .await;
        }
    }
}
async fn process(p: &Portal, key: &str, token: &str, cmd: &Value) -> Result<()> {
    let ttl = p.cfg["queue_ttl"].as_i64().unwrap_or(900);
    let mut row = loop {
        let lock = p.admission.lock().await;
        let mut row =
            p.db.get(RecordKind::Operation, key)
                .await?
                .context("removed")?;
        if row["status"] == Status::Cancelled.as_ref() {
            return Ok(());
        }
        ensure!(
            now() - row["created"].as_i64().unwrap_or(0) <= ttl,
            "expired"
        );
        if row["status"] == Status::Pending.as_ref()
            && !p.db.list(RecordKind::Operation).await?.iter().any(|o| {
                o["workspace"] == row["workspace"]
                    && (o["status"] == Status::Running.as_ref()
                        || o["status"] == Status::Pending.as_ref()
                            && o["order"].as_u64() < row["order"].as_u64())
            })
        {
            row["status"] = json!(Status::Running);
            row["started"] = json!(now());
            p.db.put(RecordKind::Operation, key, &row).await?;
            break row;
        }
        drop(lock);
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    };
    let actor = access::authenticate(p, token).await?;
    let id = text(&row["workspace"]).to_string();
    let entry = registry::entry(p, &actor, &id).await?;
    ensure!(
        row["revision"] == super::admission::revision(&entry)?,
        "configuration changed"
    );
    portal_domain::validate_request(&entry, cmd, actor.recent())?;
    let outcome = engine::execute(p, &actor, &entry, cmd).await;
    let _lock = p.admission.lock().await;
    let cancelling =
        p.db.get(RecordKind::Operation, key)
            .await?
            .is_some_and(|r| r["cancelling"] == true);
    let status = match outcome {
        Ok(v) => {
            row["output"] = v["output"].clone();
            row["result"] = v;
            Status::Succeeded
        }
        Err(_) if cancelling => Status::Cancelled,
        Err(_) if entry["reverse"] == true || entry["url"].is_string() => Status::Unknown,
        Err(_) => {
            row["error"] = json!("Workspace operation failed");
            Status::Failed
        }
    };
    row["status"] = json!(status);
    row["updated"] = json!(now());
    row["duration"] = json!(now() - row["started"].as_i64().unwrap_or_default());
    p.db.put(RecordKind::Operation, key, &row).await?;
    p.audit(
        &actor,
        text(&row["action"]),
        &id,
        &format!("{status}/{key}"),
    )
    .await?;
    history::notify(p, &actor, &id, key, status.as_ref()).await
}
