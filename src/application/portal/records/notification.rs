use crate::portal::{Actor, Portal, now};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use portal_domain::Availability;
use serde_json::json;
impl Portal {
    pub(in crate::portal) async fn notify(
        &self,
        actor: &str,
        workspace: &str,
        key: &str,
        status: &str,
    ) -> Result<()> {
        let id = format!("{actor}:{key}");
        self.db.put(RecordKind::Notifications,&id,&json!({"id":id,"actor":actor,"workspace":workspace,"title":"Workstation","message":format!("{workspace}: {status}"),"created":now(),"read":false})).await?;
        let _ = self.lifecycle.events.send(());
        Ok(())
    }
    pub(in crate::portal) async fn observe_workspace(
        &self,
        actor: &Actor,
        id: &str,
        state: Availability,
    ) -> Result<()> {
        let key = format!("{}:{id}", actor.id);
        let old = self.db.get(RecordKind::Observed, &key).await?;
        if old.as_ref().is_some_and(|v| v["state"] == state.as_ref()) {
            return Ok(());
        }
        self.db
            .put(RecordKind::Observed, &key, &json!({"state":state}))
            .await?;
        if old.is_some() || state != Availability::Online {
            self.notify(&actor.id, id, &format!("health-{id}"), state.as_ref())
                .await?;
        }
        Ok(())
    }
}
