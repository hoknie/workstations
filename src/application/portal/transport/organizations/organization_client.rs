use crate::portal::{Portal, PortalError};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::Value;
use workspaces::text;
impl Portal {
    pub(in crate::portal) async fn fetch_organization(
        &self,
        org: &Value,
        token: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value> {
        let url = format!("{}/api/portal/{path}", text(&org["url"]));
        let mut builder = if let Some(b) = body {
            let request = self.client.post(url).json(b);
            if path.ends_with("/query") {
                request.header("X-Portal-Passive", "1")
            } else {
                request
            }
        } else {
            self.client.get(url).header("X-Portal-Passive", "1")
        };
        if !token.is_empty() {
            builder = builder.bearer_auth(token)
        }
        let mut response = builder
            .send()
            .await
            .context(PortalError::OrganizationUnavailable)?;
        if response.status() == 401 && !token.is_empty() {
            let id = text(&org["id"]);
            if let Some(current) = self.db.get(RecordKind::OrgSession, id).await?
                && current["token"] == token
            {
                self.db.remove(RecordKind::OrgSession, id).await?;
                self.db
                    .remove(
                        RecordKind::OrgCatalog,
                        &format!("{}:{}", id, current["user"]),
                    )
                    .await?;
            }
        }
        match response.status().as_u16() {
            401 | 403 if path == "redeem" => anyhow::bail!(PortalError::PairRejected),
            401 | 403 if path == "me" => anyhow::bail!(PortalError::OrgSessionRejected),
            401 | 403 => anyhow::bail!(PortalError::Denied),
            404 => anyhow::bail!(PortalError::NotFound),
            409 => anyhow::bail!(PortalError::Busy),
            _ => ensure!(
                response.status().is_success(),
                PortalError::OrganizationUnavailable
            ),
        }
        let mut bytes = vec![];
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                chunk.len() + bytes.len() <= 16 * 1024 * 1024,
                "response too large"
            );
            bytes.extend(chunk);
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
}
