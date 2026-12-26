use super::super::{Actor, Portal, PortalError, access::AdminKind, now};
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

fn authorize(p: &Portal, user: &Actor) -> Result<()> {
    ensure!(
        p.team && AdminKind::Tokens.permitted(user),
        PortalError::Denied
    );
    ensure!(user.recent(), PortalError::SignInAgain);
    Ok(())
}

pub(crate) async fn pending(p: &Portal) -> Result<Value> {
    let mut tickets = p.db.list(RecordKind::Enrollment).await?;
    tickets.sort_by_key(|r| std::cmp::Reverse(r["expires"].as_i64()));
    Ok(Value::Array(
        tickets
            .into_iter()
            .map(|r| {
                json!({
                    "id":r["id"], "name":r["workspace"]["name"], "expires":r["expires"]
                })
            })
            .collect(),
    ))
}

pub(super) async fn issue(p: &Portal, user: &Actor, requested: &Value) -> Result<Value> {
    authorize(p, user)?;
    let name = requested["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 120)
        .context(PortalError::InvalidEnrollmentName)?;
    let id = Uuid::new_v4().to_string();
    let mut entry = json!({"name":name,"id":id,"server_id":id,"reverse":true});
    for field in [
        "owner",
        "environment",
        "platform",
        "description",
        "criticality",
    ] {
        if let Some(value) = requested[field].as_str().filter(|v| v.len() <= 1024) {
            entry[field] = json!(value);
        }
    }
    let token = format!(
        "{}.{}.{}",
        super::TicketKind::Join,
        id,
        Uuid::new_v4().simple()
    );
    let expires = now() + 600;
    p.audit(
        user,
        AuditEvent::EnrollmentIssue,
        &id,
        AuditOutcome::Pending,
    )
    .await?;
    ensure!(
        p.db.insert(
            RecordKind::Enrollment,
            &id,
            &json!({"id":id,"digest":hash(&token),"expires":expires,"workspace":entry})
        )
        .await?,
        "ticket already exists"
    );
    p.audit(
        user,
        AuditEvent::EnrollmentIssue,
        &id,
        AuditOutcome::Succeeded,
    )
    .await?;
    Ok(json!({"id":id,"token":token,"expires":expires}))
}

fn ticket_id(token: &str, kind: super::TicketKind) -> Result<&str> {
    let mut parts = token.split('.');
    ensure!(parts.next() == Some(kind.as_ref()), "invalid ticket");
    let id = parts.next().context("missing ticket")?;
    Uuid::parse_str(id)?;
    Ok(id)
}

pub(super) async fn redeem(p: &Portal, token: &str) -> Result<Value> {
    ensure!(p.team, "not an organization");
    let id = ticket_id(token, super::TicketKind::Join)?;
    let _edit = p.edit.lock().await;
    let record =
        p.db.get(RecordKind::Enrollment, id)
            .await?
            .context("invalid ticket")?;
    ensure!(
        record["expires"].as_i64().unwrap_or(0) > now()
            && bool::from(
                hash(token)
                    .as_bytes()
                    .ct_eq(workspaces::text(&record["digest"]).as_bytes())
            ),
        "invalid ticket"
    );
    ensure!(
        p.db.take(RecordKind::Enrollment, id).await?.is_some(),
        "ticket already used"
    );
    let credential = format!(
        "{}.{}.{}.{}",
        super::TicketKind::Device,
        id,
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    let data = json!({"id":id,"digest":hash(&credential),"created":now()});
    ensure!(
        p.db.insert(RecordKind::Workspace, id, &record["workspace"])
            .await?,
        "workspace exists"
    );
    ensure!(
        p.db.insert(RecordKind::Device, id, &data).await?,
        "device exists"
    );
    let _ = p.events.send(());
    Ok(json!({"id":id,"credential":credential,"protocol":2}))
}

pub(super) async fn connected(p: &Portal, token: &str) -> Result<String> {
    ensure!(p.team, "not an organization");
    let id = ticket_id(token, super::TicketKind::Device)?;
    let record =
        p.db.get(RecordKind::Device, id)
            .await?
            .context("invalid device")?;
    ensure!(
        bool::from(
            hash(token)
                .as_bytes()
                .ct_eq(workspaces::text(&record["digest"]).as_bytes())
        ) && p
            .db
            .get(RecordKind::Workspace, id)
            .await?
            .is_some_and(|w| w["reverse"] == true),
        "invalid device"
    );
    Ok(id.to_string())
}

pub(super) async fn revoke_pending(p: &Portal, user: &Actor, id: &str) -> Result<Value> {
    authorize(p, user)?;
    Uuid::parse_str(id)?;
    let _edit = p.edit.lock().await;
    p.audit(
        user,
        AuditEvent::EnrollmentRevoke,
        id,
        AuditOutcome::Pending,
    )
    .await?;
    // Never fall through to device removal if the agent redeemed the ticket first.
    ensure!(
        p.db.take(RecordKind::Enrollment, id).await?.is_some(),
        PortalError::EnrollmentGone
    );
    p.audit(
        user,
        AuditEvent::EnrollmentRevoke,
        id,
        AuditOutcome::Succeeded,
    )
    .await?;
    Ok(json!({"ok":true}))
}

pub(super) async fn revoke(p: &Portal, user: &Actor, id: &str) -> Result<Value> {
    authorize(p, user)?;
    Uuid::parse_str(id)?;
    let _edit = p.edit.lock().await;
    p.audit(
        user,
        AuditEvent::EnrollmentRevoke,
        id,
        AuditOutcome::Pending,
    )
    .await?;
    p.db.remove(RecordKind::Enrollment, id).await?;
    p.db.remove(RecordKind::Device, id).await?;
    super::connections::disconnect(p, id);
    if p.db
        .get(RecordKind::Workspace, id)
        .await?
        .is_some_and(|v| v["reverse"] == true)
    {
        p.db.remove(RecordKind::Workspace, id).await?;
    }
    p.audit(
        user,
        AuditEvent::EnrollmentRevoke,
        id,
        AuditOutcome::Succeeded,
    )
    .await?;
    Ok(json!({"ok":true}))
}
