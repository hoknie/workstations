use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use crate::portal::{Actor, Portal, engine, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::OperationStatus as Status;
use portal_domain::active;
use serde_json::{Value, json};
use workspaces::text;

pub(crate) fn permits(a: &Actor, row: &Value, action: authorization::Action) -> bool {
    let check = |resource: &str| {
        let w = text(&row["workspace"]);
        let profile = text(&row["profile"]);
        let allowed = |op| {
            if profile.is_empty() {
                a.allowed_unprofiled(w, resource, op)
            } else {
                a.allowed(w, profile, resource, op)
            }
        };
        allowed(authorization::Action::View.as_ref()) && allowed(action.as_ref())
    };
    if let Some(names) = row["resources"].as_array()
        && !names.is_empty()
    {
        return names.iter().all(|r| check(text(r)));
    }
    check(text(&row["resource"]))
}
pub(crate) fn redact(a: &Actor, mut row: Value) -> Value {
    let can = permits(a, &row, authorization::Action::Output);
    if let Some(obj) = row.as_object_mut() {
        obj.remove("revision");
        obj.remove("fingerprint");
        if !can {
            obj.remove("output");
            obj.remove("result");
        }
    }
    row
}
pub(crate) async fn update(
    p: &Portal,
    a: &Actor,
    id: &str,
    action: portal_domain::ReviewAction,
    body: &Value,
) -> Result<Value> {
    let _lock = p.admission.lock().await;
    let mut row =
        p.db.get(RecordKind::Operation, id)
            .await?
            .context("unknown operation")?;
    let w = text(&row["workspace"]).to_string();

    ensure!(
        active(&row["status"]) && a.visible(&w),
        "operation unavailable"
    );
    if action == portal_domain::ReviewAction::Approve {
        ensure!(
            row["status"] == Status::AwaitingApproval.as_ref()
                && row["actor"] != a.id
                && permits(a, &row, authorization::Action::Approve),
            "approval denied"
        );
        row["status"] = json!(Status::Pending);
        row["approver"] = json!(a.id);
        row["comment"] = json!(text(&body["reason"]).chars().take(500).collect::<String>());
    } else {
        ensure!(
            row["actor"] == a.id || permits(a, &row, authorization::Action::Cancel),
            "cancel denied"
        );
        if row["status"] == Status::Running.as_ref() {
            ensure!(engine::cancel(id), "cancellation unavailable");
            row["cancelling"] = json!(true);
        } else {
            row["status"] = json!(Status::Cancelled);
        }
    }
    p.audit(a, action.as_ref(), id, AuditOutcome::Accepted)
        .await?;
    row["updated"] = json!(now());
    p.db.put(RecordKind::Operation, id, &row).await?;
    Ok(redact(a, row))
}
pub(crate) async fn recover(p: &Portal) -> Result<()> {
    for mut row in p.db.list(RecordKind::Operation).await? {
        if active(&row["status"]) {
            let status = if row["status"] == Status::Running.as_ref() {
                Status::Unknown
            } else {
                Status::Cancelled
            };
            row["status"] = json!(status);
            row["updated"] = json!(now());
            p.db.put(RecordKind::Operation, text(&row["id"]), &row)
                .await?;
            p.audit(
                &Actor::root(),
                AuditEvent::Reconcile,
                text(&row["id"]),
                status.as_ref(),
            )
            .await?;
        }
    }
    Ok(())
}
