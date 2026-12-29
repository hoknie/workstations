use crate::portal::{Actor, Portal, history, mcp::projections, visibility};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use workspaces::{Operation, items, text};

pub(in crate::portal::mcp) struct Reads<'a> {
    pub(super) portal: &'a Portal,
    pub(super) actor: Actor,
    pub(super) entry: Value,
}
impl<'a> Reads<'a> {
    #[cfg(test)]
    pub(in crate::portal::mcp) fn fixture(portal: &'a Portal, actor: Actor, entry: Value) -> Self {
        Self {
            portal,
            actor,
            entry,
        }
    }
    async fn snapshot(&self) -> Result<Value> {
        self.portal
            .execute_workspace(
                &self.actor,
                &self.entry,
                &json!({"action":Operation::Status}),
            )
            .await
    }
    pub async fn status(&self, resource: Option<String>) -> Result<Value> {
        projections::status(&self.entry["id"], &self.snapshot().await?, resource)
    }
    pub async fn dependencies(&self, resource: &str) -> Result<Value> {
        projections::dependencies(&self.snapshot().await?, resource)
    }
    pub async fn operations(&self, id: Option<String>) -> Result<Value> {
        let list = history::list(
            self.portal,
            &self.actor,
            portal_domain::HistoryKind::Operations,
        )
        .await?;
        let rows = items(&list)
            .filter(|row| row["workspace"] == self.entry["id"])
            .filter(|row| id.as_ref().is_none_or(|id| row["id"] == *id))
            .filter(|row| visibility::permits(&self.actor, row, authorization::Action::View))
            .take(50)
            .map(projections::operation)
            .collect::<Vec<_>>();
        ensure!(id.is_none() || !rows.is_empty(), "unknown operation");
        Ok(json!({"operations":rows}))
    }
    pub async fn logs(&self, resource: &str, limit: Option<u8>) -> Result<Value> {
        let limit = limit.unwrap_or(20);
        ensure!(
            (1..=50).contains(&limit) && !resource.is_empty(),
            "invalid log selection"
        );
        let page = self
            .portal
            .execute_workspace(
                &self.actor,
                &self.entry,
                &json!({"action":Operation::Logs,"resource":resource}),
            )
            .await?;
        Ok(projections::page(text(&page["output"]), usize::from(limit)))
    }
}
