use super::registry::{endpoint, entries, public};
use crate::portal::{
    Actor, Portal, PortalError, audit_event::AuditEvent, audit_outcome::AuditOutcome, now,
};
use anyhow::{Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use workspaces::text;
impl Portal {
    pub(in crate::portal) async fn save_workspace(
        &self,
        a: &Actor,
        v: &Value,
        cli: bool,
    ) -> Result<Value> {
        ensure!(
            a.admin && a.allowed("", "", "", authorization::Action::Settings) && a.recent(),
            "administrator required"
        );
        let _edit = self.lifecycle.edit.lock().await;
        let id = v["id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        ensure!(portal_domain::valid_id(&id), "invalid id");
        ensure!(
            !self.settings().await?["workspaces"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|e| e["id"] == id),
            "edit managed entry in YAML"
        );
        let mut item = self
            .db
            .get(RecordKind::Workspace, &id)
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
            let path = PathBuf::from(path);
            let existing = entries(self).await?;
            let current = id.clone();
            let file = infrastructure::portal::blocking(move || {
                let file = path.canonicalize()?;
                ensure!(file.is_file(), "workspace must be a file");
                workspaces::validate(&::config::load(&file)?)?;
                ensure!(
                    !existing.iter().any(|w| w["id"] != current
                        && w["path"].as_str().is_some_and(|s| Path::new(s)
                            .canonicalize()
                            .ok()
                            .as_ref()
                            == Some(&file))),
                    "workspace already registered"
                );
                Ok(file)
            })
            .await?;
            if !item["name"].is_string() {
                item["name"] = json!(
                    file.parent()
                        .and_then(Path::file_name)
                        .and_then(|s| s.to_str())
                        .unwrap_or("Workspace")
                )
            }
            ensure!(
                item["path"] == json!(file)
                    || self.db.get(RecordKind::AgentLink, &id).await?.is_none(),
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
                    self.save_secret(tok).await?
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
        self.audit(a, AuditEvent::WorkspaceSave, &id, AuditOutcome::Requested)
            .await?;
        self.db.put(RecordKind::Workspace, &id, &item).await?;
        self.audit(a, AuditEvent::WorkspaceSave, &id, AuditOutcome::Succeeded)
            .await?;
        Ok(public(&item))
    }
}
