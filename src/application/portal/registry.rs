use super::{Actor, Portal, now};
use crate::portal::PortalError;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
use uuid::Uuid;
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
    let cfg = p.settings()?;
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
            let path = p.path.parent().unwrap_or(Path::new(".")).join(path);
            let path = if yaml.contains(text(&w["id"])) {
                path.canonicalize().unwrap_or(path)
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
            w["owner"] = json!(if p.team {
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
pub async fn save(p: &Portal, a: &Actor, v: &Value, cli: bool) -> Result<Value> {
    ensure!(
        a.admin && a.allowed("", "", "", authorization::Action::Settings) && a.recent(),
        "administrator required"
    );
    let _edit = p.edit.lock().await;
    let id = v["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    ensure!(portal_domain::valid_id(&id), "invalid id");
    ensure!(
        !p.settings()?["workspaces"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|e| e["id"] == id),
        "edit managed entry in YAML"
    );
    let mut item =
        p.db.get(RecordKind::Workspace, &id)
            .await?
            .unwrap_or_else(|| json!({"id":id,"created":now(),"owner":a.name}));
    for k in [
        "name",
        "description",
        "owner",
        "environment",
        "platform",
        "criticality",
        "server_id",
        "mode",
        "instance",
        "color",
        "icon",
        "approval",
        "bulk",
    ] {
        if !v[k].is_null() {
            item[k] = v[k].clone()
        }
    }
    if let Some(caps) = v.get("capabilities") {
        ensure!(
            caps.as_array()
                .is_some_and(|v| v.iter().all(Value::is_string)),
            "invalid capabilities"
        );
        item["capabilities"] = caps.clone();
    }
    if let Some(path) = v["path"].as_str() {
        ensure!(
            cli && item["reverse"] != true,
            "local paths require the trusted CLI"
        );
        let file = PathBuf::from(path).canonicalize()?;
        ensure!(file.is_file(), "workspace must be a file");
        workspaces::validate(&::config::load(&file)?)?;
        ensure!(
            !entries(p).await?.iter().any(|w| w["id"] != id
                && w["path"]
                    .as_str()
                    .is_some_and(|s| Path::new(s).canonicalize().ok().as_ref() == Some(&file))),
            "workspace already registered"
        );
        if !item["name"].is_string() {
            item["name"] = json!(
                file.parent()
                    .and_then(Path::file_name)
                    .and_then(|s| s.to_str())
                    .unwrap_or("Workspace")
            )
        }
        ensure!(
            item["path"] == json!(file) || p.db.get(RecordKind::AgentLink, &id).await?.is_none(),
            PortalError::AgentLinked
        );
        item["path"] = json!(file);
        ensure!(!item["url"].is_string(), "cannot change workspace type");
    }
    if let Some(url) = v["url"].as_str() {
        ensure!(
            !item["path"].is_string() && item["reverse"] != true,
            "cannot change workspace type"
        );
        let origin = endpoint(url)?.origin().ascii_serialization();
        if item["url"] != origin {
            item["token"] = Value::Null
        }
        item["url"] = json!(origin);
    }
    if let Some(tok) = v["token"].as_str().filter(|s| !s.is_empty()) {
        ensure!(item["url"].is_string(), "token requires remote workspace");
        item["token"] = json!(
            if cli && (tok.starts_with("env:") || tok.starts_with("file:")) {
                tok.to_owned()
            } else {
                p.save_secret(tok)?
            }
        );
    }
    ensure!(
        !text(&item["name"]).trim().is_empty()
            && (item["reverse"] == true
                || item["path"].is_string()
                || item["url"].is_string() && item["token"].is_string()),
        "expected name and URL with token, or registered path"
    );
    p.audit(a, AuditEvent::WorkspaceSave, &id, AuditOutcome::Requested)
        .await?;
    p.db.put(RecordKind::Workspace, &id, &item).await?;
    p.audit(a, AuditEvent::WorkspaceSave, &id, AuditOutcome::Succeeded)
        .await?;
    Ok(public(&item))
}
pub async fn remove(p: &Portal, a: &Actor, id: &str) -> Result<Value> {
    ensure!(
        a.admin && a.recent() && a.allowed("", "", "", authorization::Action::Settings),
        PortalError::AdminRequired
    );
    let _guard = p.edit.lock().await;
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
