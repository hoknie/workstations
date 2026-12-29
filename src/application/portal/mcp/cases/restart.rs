use super::Workspace;
use crate::portal::{Caller, engine, operations, visibility};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use uuid::Uuid;
use workspaces::{Operation, strings};

impl Workspace {
    pub(in crate::portal::mcp) async fn restart(
        &self,
        resource: String,
        request_id: String,
        confirm: impl AsyncFnOnce(&Value) -> Result<()>,
    ) -> Result<Value> {
        let request = format!("mcp:{}", Uuid::parse_str(&request_id)?);
        ensure!(!resource.is_empty(), "missing resource");
        let (actor, entry) = self.resolve().await?;
        let key = operations::operation_key(&actor.id, &self.id, &request)?;
        let receipt = |row: Value| json!({"operation_id":row["id"],"status":row["status"]});
        if let Some(row) = self.portal.db.get(RecordKind::Operation, &key).await? {
            ensure!(
                row["resource"] == resource
                    && row["action"] == Operation::Restart.as_ref()
                    && row["actor"] == actor.id
                    && visibility::permits(&actor, &row, authorization::Action::View),
                "request conflict"
            );
            return Ok(receipt(row));
        }
        let info = engine::impact(entry.clone(), resource.clone()).await?;
        let profile = info["profile"].as_str().context("missing profile")?;
        let deps = strings(&info["dependencies"])
            .map(|name| actor.dependency_effect(&self.id, &info, name))
            .collect::<Result<Vec<_>>>()?;
        let plan = json!({"action":Operation::Restart,"resource":resource,"request_id":request,
        "expected_revision":info["revision"],"expected_profile":profile,"confirm":entry["name"],
        "mcp_registration":operations::revision(&entry).await?,"mcp_dependencies":deps});
        self.portal
            .preflight_workspace(&actor, &entry, &plan)
            .await?;
        confirm(&plan).await?;
        let (current, _) = self.resolve().await?;
        ensure!(current.id == actor.id, "identity changed");
        let caller = Caller {
            portal: &self.portal,
            actor: &current,
            token: &self.token,
        };
        Ok(receipt(operations::submit(caller, &self.id, &plan).await?))
    }
}
