use super::{Actor, Portal, now, operations};
use crate::portal::PortalError;
use anyhow::{Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::{Availability, HistoryKind};
use serde_json::{Value, json};
use uuid::Uuid;
use workspaces::text;
pub async fn notify(p: &Portal, a: &Actor, workspace: &str, key: &str, status: &str) -> Result<()> {
    let id = format!("{}:{key}", a.id);
    p.db.put(RecordKind::Notifications,&id,&json!({"id":id,"actor":a.id,"workspace":workspace,"title":"Workstation","message":format!("{workspace}: {status}"),"created":now(),"read":false})).await?;
    let _ = p.events.send(());
    Ok(())
}
pub async fn observe(p: &Portal, a: &Actor, id: &str, state: Availability) -> Result<()> {
    let key = format!("{}:{id}", a.id);
    let old = p.db.get(RecordKind::Observed, &key).await?;
    if old.as_ref().is_some_and(|v| v["state"] == state.as_ref()) {
        return Ok(());
    }
    p.db.put(RecordKind::Observed, &key, &json!({"state":state}))
        .await?;
    if old.is_some() || state != Availability::Online {
        notify(p, a, id, &format!("health-{id}"), state.as_ref()).await?;
    }
    Ok(())
}
fn own_notification(a: &Actor, row: &Value) -> bool {
    row["actor"] == a.id && a.visible(text(&row["workspace"]))
}

pub async fn mark_all(p: &Portal, a: &Actor) -> Result<Value> {
    let updated =
        p.db.mark_notifications_read(|row| own_notification(a, row))
            .await?;
    if updated > 0 {
        let _ = p.events.send(());
    }
    Ok(json!({"updated": updated}))
}

pub async fn list(p: &Portal, a: &Actor, kind: HistoryKind) -> Result<Value> {
    let mut rows = Vec::new();
    if kind == HistoryKind::Audit {
        ensure!(
            a.allowed("", "", "", authorization::Action::Audit),
            PortalError::AuditDenied
        )
    }
    for row in p.db.list(kind.record()).await? {
        let id = text(&row["workspace"]);
        if kind == HistoryKind::Operations {
            if !a.visible(id)
                || row["actor"] != a.id
                    && !operations::permits(a, &row, authorization::Action::History)
                    && !operations::permits(a, &row, authorization::Action::Approve)
            {
                continue;
            }
            rows.push(operations::redact(a, row));
        } else if kind == HistoryKind::Audit || own_notification(a, &row) {
            rows.push(row)
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r["created"].as_i64()));
    Ok(json!(rows))
}
pub async fn mark(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    let mut row =
        p.db.get(RecordKind::Notifications, id)
            .await?
            .unwrap_or_default();
    ensure!(own_notification(a, &row), PortalError::Denied);
    row["read"] = json!(true);
    p.db.put(RecordKind::Notifications, id, &row).await?;
    Ok(row)
}
pub async fn prune(p: &Portal) -> Result<()> {
    for row in p.db.list(RecordKind::OrgCatalog).await? {
        if let Some(id) = row["id"].as_str()
            && row["until"].as_i64().unwrap_or(0) < now()
        {
            p.db.remove(RecordKind::OrgCatalog, id).await?;
        }
    }
    for k in [
        RecordKind::OidcState,
        RecordKind::Sessions,
        RecordKind::Invitations,
        RecordKind::Bootstrap,
        RecordKind::Pair,
        RecordKind::Enrollment,
    ] {
        for v in p.db.list(k).await? {
            if let Some(id) = v["id"].as_str()
                && v["expires"].as_i64().is_some_and(|t| t < now())
            {
                p.db.remove(k, id).await?;
                p.db.remove(RecordKind::Touch, id).await?;
            }
        }
    }
    let retention = &p.cfg["retention"];
    let cutoff = |name: &str, days: i64| {
        now() - 86400 * retention[name].as_i64().unwrap_or(days).clamp(1, 36500)
    };
    for (kind, ttl) in [
        (HistoryKind::Notifications, cutoff("notifications", 30)),
        (HistoryKind::Audit, cutoff("audit", 90)),
        (HistoryKind::Operations, cutoff("operations", 30)),
    ] {
        let mut rows = p.db.list(kind.record()).await?;
        rows.sort_by_key(|r| std::cmp::Reverse(r["created"].as_i64()));
        for (index, mut row) in rows.into_iter().enumerate() {
            if portal_domain::active(&row["status"]) {
                continue;
            }
            let id = text(&row["id"]).to_owned();
            let created = row["created"].as_i64().unwrap_or(0);
            let limit = if row["approver"].is_string() {
                cutoff("approvals", 90)
            } else {
                ttl
            };
            if created < limit
                || index >= p.cfg["max_history"].as_u64().unwrap_or(100000).max(1) as usize
            {
                p.db.remove(kind.record(), &id).await?;
            } else if kind == HistoryKind::Operations
                && created < cutoff("output", 7)
                && row.get("result").is_some()
            {
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("result");
                    obj.remove("output");
                }
                p.db.put(kind.record(), &id, &row).await?;
            }
        }
    }
    Ok(())
}
pub fn fresh_id() -> String {
    Uuid::new_v4().to_string()
}
