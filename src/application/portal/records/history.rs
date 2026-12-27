use super::super::{Actor, Portal, now, visibility};

use crate::portal::PortalError;

use anyhow::{Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::HistoryKind;
use serde_json::{Value, json};
use uuid::Uuid;
use workspaces::text;
pub(super) fn own_notification(actor: &Actor, row: &Value) -> bool {
    row["actor"] == actor.id && actor.visible(text(&row["workspace"]))
}

pub async fn clear_notifications(portal: &Portal, actor: &Actor) -> Result<Value> {
    let removed = portal
        .db
        .clear_notifications(|row| own_notification(actor, row))
        .await?;
    if removed > 0 {
        let _ = portal.lifecycle.events.send(());
    }
    Ok(json!({"removed":removed}))
}

pub async fn mark_all(portal: &Portal, actor: &Actor) -> Result<Value> {
    let updated = portal
        .db
        .mark_notifications_read(|row| own_notification(actor, row))
        .await?;
    if updated > 0 {
        let _ = portal.lifecycle.events.send(());
    }
    Ok(json!({"updated": updated}))
}

pub async fn list(portal: &Portal, actor: &Actor, kind: HistoryKind) -> Result<Value> {
    let mut rows = Vec::new();
    if kind == HistoryKind::Audit {
        ensure!(
            actor.allowed("", "", "", authorization::Action::Audit),
            PortalError::AuditDenied
        )
    }
    for row in portal.db.list(kind.record()).await? {
        let id = text(&row["workspace"]);
        if kind == HistoryKind::Operations {
            if !actor.visible(id)
                || row["actor"] != actor.id
                    && !visibility::permits(actor, &row, authorization::Action::History)
                    && !visibility::permits(actor, &row, authorization::Action::Approve)
            {
                continue;
            }
            let mut row = visibility::redact(actor, row);
            if portal_domain::active(&row["status"]) {
                portal.lifecycle.progress.project(&mut row, false);
                portal.lifecycle.progress.project_waits(actor, &mut row);
            }
            rows.push(row);
        } else if kind == HistoryKind::Audit || own_notification(actor, &row) {
            rows.push(row)
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r["created"].as_i64()));
    Ok(json!(rows))
}
pub async fn mark(portal: &Portal, actor: &Actor, id: &str) -> Result<Value> {
    let row = portal
        .db
        .mark_notification_read(id, |row| own_notification(actor, row))
        .await?
        .ok_or(PortalError::Denied)?;
    let _ = portal.lifecycle.events.send(());
    Ok(row)
}
pub async fn prune(portal: &Portal) -> Result<()> {
    for row in portal.db.list(RecordKind::OrgCatalog).await? {
        if let Some(id) = row["id"].as_str()
            && row["until"].as_i64().unwrap_or(0) < now()
        {
            portal.db.remove(RecordKind::OrgCatalog, id).await?;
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
        for v in portal.db.list(k).await? {
            if let Some(id) = v["id"].as_str()
                && v["expires"].as_i64().is_some_and(|t| t < now())
            {
                portal.db.remove(k, id).await?;
                portal.db.remove(RecordKind::Touch, id).await?;
            }
        }
    }
    let retention = &portal.configuration.cfg["retention"];
    let cutoff = |name: &str, days: i64| {
        now() - 86400 * retention[name].as_i64().unwrap_or(days).clamp(1, 36500)
    };
    for (kind, ttl) in [
        (HistoryKind::Notifications, cutoff("notifications", 30)),
        (HistoryKind::Audit, cutoff("audit", 90)),
        (HistoryKind::Operations, cutoff("operations", 30)),
    ] {
        let mut rows = portal.db.list(kind.record()).await?;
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
                || index
                    >= portal.configuration.cfg["max_history"]
                        .as_u64()
                        .unwrap_or(100000)
                        .max(1) as usize
            {
                portal.db.remove(kind.record(), &id).await?;
            } else if kind == HistoryKind::Operations
                && created < cutoff("output", 7)
                && row.get("result").is_some()
            {
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("result");
                    obj.remove("output");
                }
                portal.db.put(kind.record(), &id, &row).await?;
            }
        }
    }
    Ok(())
}
pub fn fresh_id() -> String {
    Uuid::new_v4().to_string()
}
