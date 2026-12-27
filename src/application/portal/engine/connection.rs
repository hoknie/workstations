use super::{TicketKind, agent, local, managed::authorize};
use crate::portal::{
    Actor, Portal, PortalError, agent_link::AgentLink, audit_event::AuditEvent,
    audit_outcome::AuditOutcome, registry,
};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use workspaces::text;
impl Portal {
    pub(in crate::portal) async fn connect_agent(
        &self,
        a: &Actor,
        id: &str,
        q: &Value,
    ) -> Result<Value> {
        authorize(self, a)?;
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
        let _guard = self.lifecycle.edit.lock().await;
        let entry = registry::entry(self, a, id).await?;
        ensure!(
            entry["path"].is_string() && !entry["url"].is_string() && entry["reverse"] != true,
            PortalError::Denied
        );
        ensure!(
            !infrastructure::portal::blocking({
                let entry = entry.clone();
                move || local::load(&entry)
            })
            .await
            .context(PortalError::WorkspaceUnavailable)?
            .preview,
            PortalError::Denied
        );
        ensure!(
            self.db.get(RecordKind::AgentLink, id).await?.is_none(),
            PortalError::AgentLinked
        );
        self.audit(a, AuditEvent::AgentConnect, id, AuditOutcome::Requested)
            .await?;
        // The API accepts literal tickets only. Never resolve CLI file: or env: references.
        let device = agent::register(&url, ticket).await.map_err(|e| {
            e.downcast::<PortalError>()
                .unwrap_or(PortalError::OrganizationUnavailable)
        })?;
        let record = json!({"id":id,"url":url,"credential":device["credential"],"path":entry["path"],"mode":entry["mode"]});
        ensure!(
            self.db.insert(RecordKind::AgentLink, id, &record).await?,
            PortalError::AgentLinked
        );
        let link = AgentLink::start(&record, entry)?;
        let result = link.public();
        self.agents.lock().await.insert(id.to_owned(), link);
        self.audit(a, AuditEvent::AgentConnect, id, AuditOutcome::Succeeded)
            .await?;
        Ok(result)
    }
}
