use crate::portal::{Actor, Portal, access, registry};
use anyhow::{Result, ensure};
use serde_json::Value;

pub(in crate::portal::mcp) struct Workspace {
    pub(super) portal: Portal,
    pub(super) id: String,
    pub(super) token: String,
}
impl Workspace {
    pub(in crate::portal::mcp) async fn open(
        portal: Portal,
        id: String,
        session: Option<&str>,
    ) -> Result<Self> {
        let token = if portal.configuration.team {
            let token = session
                .filter(|t| !t.starts_with("svc."))
                .ok_or_else(|| anyhow::anyhow!("user session required"))?;
            token.to_owned()
        } else {
            portal.configuration.token.clone()
        };
        let workspace = Self { portal, id, token };
        workspace.resolve().await?;
        Ok(workspace)
    }
    pub(in crate::portal::mcp) fn id(&self) -> &str {
        &self.id
    }
    pub(in crate::portal::mcp) async fn reads(&self) -> Result<super::reads::Reads<'_>> {
        let (actor, entry) = self.resolve().await?;
        Ok(super::reads::Reads {
            portal: &self.portal,
            actor,
            entry,
        })
    }
    pub(super) async fn resolve(&self) -> Result<(Actor, Value)> {
        let actor = access::authenticate(&self.portal, &self.token).await?;
        let entry = registry::entry(&self.portal, &actor, &self.id).await?;
        ensure!(
            entry["path"].is_string() && !entry["url"].is_string() && entry["reverse"] != true,
            "local workspace required"
        );
        Ok((actor, entry))
    }
}
