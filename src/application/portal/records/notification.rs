use super::history::own_notification;
use crate::portal::{Actor, Portal, now};
use anyhow::Result;
use infrastructure::portal::RecordKind;
use portal_domain::Availability;
use serde_json::{Value, json};
use workspaces::text;
impl Portal {
    pub(in crate::portal) async fn notification_page(
        &self,
        actor: &Actor,
        filter: portal_domain::NotificationFilter,
        offset: usize,
    ) -> Result<Value> {
        use sha2::{Digest, Sha256};
        const PAGE_SIZE: usize = 10;
        let mut unread = std::collections::BTreeMap::<&str, usize>::new();
        let mut revision = Sha256::new();
        let rows = self.db.list(RecordKind::Notifications).await?;
        let mut matches = Vec::new();
        for row in rows.iter().filter(|row| own_notification(actor, row)) {
            let workspace = text(&row["workspace"]);
            let read = row["read"] == true;
            if !read {
                *unread.entry(workspace).or_default() += 1;
            }
            // The same health ID can change status or be marked read between pages.
            revision.update(serde_json::to_vec(row)?);
            let status = text(&row["message"])
                .strip_prefix(workspace)
                .and_then(|v| v.strip_prefix(": "))
                .unwrap_or_default();
            if filter.matches(read, status) {
                matches.push(row);
            }
        }
        let total = matches.len();
        // Match the legacy list order, including the store's ID tie-break for equal seconds.
        matches.sort_by_key(|row| std::cmp::Reverse(row["created"].as_i64()));
        let items = matches
            .into_iter()
            .skip(offset)
            .take(PAGE_SIZE)
            .collect::<Vec<_>>();
        Ok(
            json!({"items":items,"total":total,"unread":unread,"revision":format!("{:x}",revision.finalize())}),
        )
    }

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
