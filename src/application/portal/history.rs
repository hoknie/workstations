use super::{Actor, Portal, now, operations};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use uuid::Uuid;
use workspaces::text;
pub async fn notify(p: &Portal, a: &Actor, workspace: &str, key: &str, status: &str) -> Result<()> {
    let id = format!("{}:{key}", a.id);
    p.db.put("notifications",&id,&json!({"id":id,"actor":a.id,"workspace":workspace,"title":"Workstation","message":format!("{workspace}: {status}"),"created":now(),"read":false})).await?;
    let _ = p.events.send(());
    Ok(())
}
pub async fn observe(p: &Portal, a: &Actor, id: &str, state: &str) -> Result<()> {
    let key = format!("{}:{id}", a.id);
    let old = p.db.get("observed", &key).await?;
    if old.as_ref().is_some_and(|v| v["state"] == state) {
        return Ok(());
    }
    p.db.put("observed", &key, &json!({"state":state})).await?;
    if old.is_some() || state != "online" {
        notify(p, a, id, &format!("health-{id}"), state).await?;
    }
    Ok(())
}
pub async fn list(p: &Portal, a: &Actor, kind: &str) -> Result<Value> {
    let mut rows = Vec::new();
    if kind == "audit" {
        ensure!(
            a.allowed("", "", "", authorization::Action::Audit),
            "audit denied"
        )
    }
    for row in p.db.list(kind).await? {
        let id = text(&row["workspace"]);
        if kind == "operation" {
            if !a.visible(id)
                || row["actor"] != a.id
                    && !operations::permits(a, &row, "history")
                    && !operations::permits(a, &row, "approve")
            {
                continue;
            }
            rows.push(operations::redact(a, row));
        } else if kind == "audit" || row["actor"] == a.id && a.visible(id) {
            rows.push(row)
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r["created"].as_i64()));
    Ok(json!(rows))
}
pub async fn mark(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    let mut row = p.db.get("notifications", id).await?.unwrap_or_default();
    ensure!(row["actor"] == a.id, "denied");
    row["read"] = json!(true);
    p.db.put("notifications", id, &row).await?;
    Ok(row)
}
pub async fn prune(p: &Portal) -> Result<()> {
    for row in p.db.list("org_catalog").await? {
        if let Some(id) = row["id"].as_str()
            && row["until"].as_i64().unwrap_or(0) < now()
        {
            p.db.remove("org_catalog", id).await?;
        }
    }
    for k in ["oidc_state", "sessions", "invitations", "bootstrap", "pair"] {
        for v in p.db.list(k).await? {
            if let Some(id) = v["id"].as_str()
                && v["expires"].as_i64().is_some_and(|t| t < now())
            {
                p.db.remove(k, id).await?;
                p.db.remove("touch", id).await?;
            }
        }
    }
    let retention = &p.cfg["retention"];
    let cutoff = |name: &str, days: i64| {
        now() - 86400 * retention[name].as_i64().unwrap_or(days).clamp(1, 36500)
    };
    for (kind, ttl) in [
        ("notifications", cutoff("notifications", 30)),
        ("audit", cutoff("audit", 90)),
        ("operation", cutoff("operations", 30)),
    ] {
        let mut rows = p.db.list(kind).await?;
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
                p.db.remove(kind, &id).await?;
            } else if kind == "operation"
                && created < cutoff("output", 7)
                && row.get("result").is_some()
            {
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("result");
                    obj.remove("output");
                }
                p.db.put(kind, &id, &row).await?;
            }
        }
    }
    Ok(())
}
pub fn fresh_id() -> String {
    Uuid::new_v4().to_string()
}
