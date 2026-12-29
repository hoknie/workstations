use crate::portal::{Caller, RemoteCollection};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use portal_domain::valid_id;
use serde_json::{Value, json};
use workspaces::text;
impl Caller<'_> {
    pub(in crate::portal::transport) async fn proxy(
        self,
        composite: &str,
        kind: RemoteCollection,
        suffix: &str,
        body: Option<&Value>,
    ) -> Result<Value> {
        let p = self.portal;
        ensure!(
            !p.configuration.team && self.actor.admin,
            "personal mode only"
        );
        let (org, id) = composite.split_once('~').context("invalid id")?;
        ensure!(
            valid_id(org)
                && valid_id(id)
                && matches!(
                    suffix,
                    "" | "/layout" | "/query" | "/operations" | "/approve" | "/cancel"
                ),
            "invalid selector"
        );
        let entry =
            p.db.get(RecordKind::Organization, org)
                .await?
                .context("unknown organization")?;
        let session =
            p.db.get(RecordKind::OrgSession, org)
                .await?
                .context("not signed in")?;
        let mut r = p
            .fetch_organization(
                &entry,
                text(&session["token"]),
                &format!("{kind}/{id}{suffix}"),
                body,
            )
            .await?;
        ensure!(
            p.db.get(RecordKind::OrgSession, org).await?.as_ref() == Some(&session),
            "session changed"
        );
        if r["workspace"].is_string() {
            r["workspace"] = json!(format!("{org}~{}", text(&r["workspace"])));
            r["id"] = json!(format!("{org}~{}", text(&r["id"])));
        }
        Ok(r)
    }
}
