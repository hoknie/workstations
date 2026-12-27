use crate::portal::agent_link::AgentLink;
use crate::portal::{
    Actor, Portal, PortalError, audit_event::AuditEvent, audit_outcome::AuditOutcome, registry,
};
use anyhow::{Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use workspaces::text;

pub(crate) async fn resume(p: &Portal) -> Result<()> {
    if p.configuration.team {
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
    if p.configuration.team {
        return;
    }
    let agents = p.agents.lock().await;
    for row in rows {
        if let Some(link) = agents.get(text(&row["id"])) {
            row["agent"] = link.public();
        }
    }
}

pub(super) fn authorize(p: &Portal, a: &Actor) -> Result<()> {
    ensure!(
        !p.configuration.team
            && a.admin
            && a.recent()
            && a.allowed("", "", "", authorization::Action::Settings),
        PortalError::AdminRequired
    );
    Ok(())
}

pub(crate) async fn disconnect(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    authorize(p, a)?;
    let _guard = p.lifecycle.edit.lock().await;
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
