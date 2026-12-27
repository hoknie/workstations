use super::super::{Actor, Portal};

use crate::portal::PortalError;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path};

use workspaces::text;
pub fn endpoint(s: &str) -> Result<url::Url> {
    let url = url::Url::parse(s)?;
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/"
            && (url.scheme() == "https"
                || url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))),
        "expected HTTPS origin or loopback HTTP"
    );
    Ok(url)
}
pub fn public(e: &Value) -> Value {
    let mut out = json!({});
    for key in [
        "id",
        "name",
        "description",
        "owner",
        "platform",
        "environment",
        "criticality",
        "color",
        "icon",
        "capabilities",
        "server_id",
        "reverse",
        "created",
        "approval",
        "bulk",
    ] {
        if !e[key].is_null() {
            out[key] = e[key].clone()
        }
    }
    for (name, options) in workspaces::fields(&e["actions"]) {
        out["actions"][name] = json!({"risk":options["risk"],"approval":options["approval"]});
    }
    out["kind"] = json!(if e["reverse"] == true {
        portal_domain::ConnectionKind::Reverse
    } else if e["url"].is_string() {
        portal_domain::ConnectionKind::Remote
    } else {
        portal_domain::ConnectionKind::Local
    });
    out
}
pub async fn entries(p: &Portal) -> Result<Vec<Value>> {
    let cfg = p.settings().await?;
    let mut rows = cfg["workspaces"].as_array().cloned().unwrap_or_default();
    let yaml: HashSet<String> = rows.iter().map(|w| text(&w["id"]).to_owned()).collect();
    rows.extend(
        p.db.list(RecordKind::Workspace)
            .await?
            .into_iter()
            .filter(|w| !yaml.contains(text(&w["id"]))),
    );
    for w in &mut rows {
        if let Some(path) = w["path"].as_str() {
            let path = p
                .configuration
                .path
                .parent()
                .unwrap_or(Path::new("."))
                .join(path);
            let path = if yaml.contains(text(&w["id"])) {
                tokio::fs::canonicalize(&path).await.unwrap_or(path)
            } else {
                path
            };
            w["path"] = json!(path);
        }
        let env = &cfg["environments"][text(&w["environment"])];
        for key in ["criticality", "color", "icon", "bulk", "approval"] {
            if !env[key].is_null() {
                w[key] = env[key].clone()
            }
        }
        if !w["owner"].is_string() {
            w["owner"] = json!(if p.configuration.team {
                cfg["organization"].as_str().unwrap_or("Team")
            } else {
                "Personal"
            })
        }
        if !w["server_id"].is_string() {
            w["server_id"] = w["id"].clone()
        }
    }
    Ok(rows)
}
pub async fn entry(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    ensure!(a.visible(id), PortalError::NotFound);
    entries(p)
        .await?
        .into_iter()
        .find(|w| w["id"] == id)
        .context(PortalError::WorkspaceUnavailable)
}
pub async fn remove(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    ensure!(
        a.admin && a.recent() && a.allowed("", "", "", authorization::Action::Settings),
        PortalError::AdminRequired
    );
    let _guard = p.lifecycle.edit.lock().await;
    let old =
        p.db.get(RecordKind::Workspace, id)
            .await?
            .context("managed in YAML or unavailable")?;
    ensure!(
        p.db.get(RecordKind::AgentLink, id).await?.is_none(),
        PortalError::AgentLinked
    );
    ensure!(old["reverse"] != true, "revoke enrolled device instead");
    p.audit(a, AuditEvent::WorkspaceRemove, id, AuditOutcome::Requested)
        .await?;
    p.db.remove(RecordKind::Workspace, id).await?;
    p.audit(a, AuditEvent::WorkspaceRemove, id, AuditOutcome::Succeeded)
        .await?;
    Ok(json!({"id":id}))
}
