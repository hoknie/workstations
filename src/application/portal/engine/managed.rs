use super::agent_link::AgentLink;
use super::{TicketKind, agent, local};
use crate::portal::{
    Actor, Portal, PortalError, audit_event::AuditEvent, audit_outcome::AuditOutcome, registry,
};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use workspaces::text;

pub(crate) async fn resume(p: &Portal) -> Result<()> {
    if p.team {
        return Ok(());
    }
    let records = p.db.list(RecordKind::AgentLink).await?;
    if records.is_empty() {
        return Ok(());
    }
    let entries = registry::entries(p).await?;
    let mut agents = p.agents.lock().await;
    for record in records {
        let id = text(&record["id"]);
        if let Some(entry) = entries.iter().find(|w| w["id"] == id) {
            agents.insert(id.to_owned(), AgentLink::start(&record, entry.clone())?);
        } else {
            p.db.remove(RecordKind::AgentLink, id).await?;
        }
    }
    Ok(())
}

pub(crate) async fn annotate(p: &Portal, rows: &mut [Value]) {
    if p.team {
        return;
    }
    let agents = p.agents.lock().await;
    for row in rows {
        if let Some(link) = agents.get(text(&row["id"])) {
            row["agent"] = link.public();
        }
    }
}

fn authorize(p: &Portal, a: &Actor) -> Result<()> {
    ensure!(
        !p.team && a.admin && a.recent() && a.allowed("", "", "", authorization::Action::Settings),
        PortalError::AdminRequired
    );
    Ok(())
}

pub(crate) async fn connect(p: &Portal, a: &Actor, id: &str, q: &Value) -> Result<Value> {
    authorize(p, a)?;
    let url = registry::endpoint(text(&q["url"]).trim())
        .context(PortalError::OrganizationUnavailable)?
        .origin()
        .ascii_serialization();
    let ticket = text(&q["token"]).trim();
    ensure!(
        ticket.len() <= 256
            && ticket
                .split_once('.')
                .is_some_and(|(prefix, _)| prefix == TicketKind::Join.as_ref()),
        PortalError::InvalidJoinToken
    );
    let _guard = p.edit.lock().await;
    let entry = registry::entry(p, a, id).await?;
    ensure!(
        entry["path"].is_string() && !entry["url"].is_string() && entry["reverse"] != true,
        PortalError::Denied
    );
    ensure!(
        !local::load(&entry)
            .context(PortalError::WorkspaceUnavailable)?
            .preview,
        PortalError::Denied
    );
    ensure!(
        p.db.get(RecordKind::AgentLink, id).await?.is_none(),
        PortalError::AgentLinked
    );
    p.audit(a, AuditEvent::AgentConnect, id, AuditOutcome::Requested)
        .await?;
    // The API accepts literal tickets only. Never resolve CLI file: or env: references.
    let device = agent::register(&url, ticket).await.map_err(|e| {
        e.downcast::<PortalError>()
            .unwrap_or(PortalError::OrganizationUnavailable)
    })?;
    let record = json!({"id":id,"url":url,"credential":device["credential"],"path":entry["path"],"mode":entry["mode"]});
    ensure!(
        p.db.insert(RecordKind::AgentLink, id, &record).await?,
        PortalError::AgentLinked
    );
    let link = AgentLink::start(&record, entry)?;
    let result = link.public();
    p.agents.lock().await.insert(id.to_owned(), link);
    p.audit(a, AuditEvent::AgentConnect, id, AuditOutcome::Succeeded)
        .await?;
    Ok(result)
}

pub(crate) async fn disconnect(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    authorize(p, a)?;
    let _guard = p.edit.lock().await;
    p.audit(a, AuditEvent::AgentDisconnect, id, AuditOutcome::Requested)
        .await?;
    p.db.remove(RecordKind::AgentLink, id).await?;
    if let Some(mut link) = p.agents.lock().await.remove(id)
        && let Some(task) = link.task.take()
    {
        task.abort();
        let _ = task.await;
    }
    p.audit(a, AuditEvent::AgentDisconnect, id, AuditOutcome::Succeeded)
        .await?;
    Ok(json!({}))
}
