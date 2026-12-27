use super::{now, registry};

use super::{
    Actor, Portal,
    records::configuration::{editable, hash, mask},
};
use crate::portal::PortalError;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use crate::portal::types::config_request::ConfigRequest;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use infrastructure::portal::private_write;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

use workspaces::text;

impl Portal {
    pub(in crate::portal) async fn configure(
        &self,
        a: &Actor,
        id: Option<&str>,
        request: ConfigRequest<'_>,
    ) -> Result<Value> {
        let _edit = self.lifecycle.edit.lock().await;
        let target = id.unwrap_or("");
        let kind = format!("revision:{target}");
        ensure!(
            a.allowed(target, "", "", authorization::Action::Config)
                && (if id.is_some() {
                    self.settings().await?["workspace_edit"] == true
                        && a.allowed(target, "", "", authorization::Action::ConfigEdit)
                        && a.allowed(target, "", "", authorization::Action::Reveal)
                } else {
                    a.admin && a.allowed("", "", "", authorization::Action::Settings)
                }),
            PortalError::ConfigurationAccessDenied
        );
        ensure!(a.recent(), PortalError::SignInAgain);
        if matches!(request, ConfigRequest::History) {
            let mut rows = self.db.list(&kind).await?;
            rows.sort_by_key(|row| std::cmp::Reverse(row["created"].as_i64()));
            for row in &mut rows {
                row.as_object_mut().unwrap().remove("source");
            }
            return Ok(json!(rows));
        }
        let file = if let Some(id) = id {
            let e = registry::entry(self, a, id).await?;
            let path = PathBuf::from(e["path"].as_str().context("local files only")?);
            ensure!(
                path == tokio::fs::canonicalize(&path).await?,
                "workspace must be relinked"
            );
            Some(path)
        } else {
            None
        };
        let previous = if let Some(path) = &file {
            tokio::fs::read_to_string(path).await?
        } else {
            yaml_serde::to_string(&editable(&self.effective().await?))?
        };
        let rev = hash(&previous);
        let ConfigRequest::Edit(q) = request else {
            return Ok(
                json!({"revision":rev,"yaml":previous,"source":if file.is_some(){"file"}else{"overlay"}}),
            );
        };
        ensure!(
            a.allowed(target, "", "", authorization::Action::ConfigEdit),
            "editing disabled"
        );
        ensure!(q["revision"] == rev, PortalError::RevisionConflict);
        let source = if let Some(r) = q["restore"].as_str() {
            let stored = self.db.get(&kind, r).await?.context("unknown revision")?;
            text(&stored["source"]).to_owned()
        } else {
            q["yaml"].as_str().context("missing yaml")?.to_string()
        };
        let validation_path = file.clone();
        let (doc, source) = infrastructure::portal::blocking(move || {
            let doc = if let Some(path) = &validation_path {
                let next = ::config::validate_workspace_text(path, source.as_bytes())?;
                workspaces::validate(&next)?;
                next
            } else {
                let next: Value = yaml_serde::from_str(&source)?;
                ::config::validate_portal(&next)?;
                ensure!(editable(&next) == next, "protected YAML settings");
                next
            };
            Ok((doc, source))
        })
        .await?;
        if q["check"] == true {
            return Ok(json!({"valid":true}));
        }
        let mut old: Value = yaml_serde::from_str(&previous).unwrap_or(Value::Null);
        mask(&mut old);
        let version = json!({"revision":rev,"actor":a.id,"created":now(),"yaml":yaml_serde::to_string(&old)?,"source":previous});
        self.audit(a, AuditEvent::ConfigWrite, target, AuditOutcome::Requested)
            .await?;
        self.db.put(&kind, &rev, &version).await?;
        if let Some(path) = file {
            let content = source.clone();
            infrastructure::portal::blocking(move || {
                let _lock = infrastructure::providers::application_state::ApplicationState::load(
                    &path,
                    None,
                    workspaces::RunMode::Development,
                )?
                .lock()?;
                ensure!(
                    fs::read_to_string(&path)? == previous,
                    PortalError::RevisionConflict
                );
                private_write(&path, content.as_bytes())
            })
            .await?;
        } else {
            self.db.put(RecordKind::Settings, "overlay", &doc).await?;
        }
        let current = if id.is_none() {
            yaml_serde::to_string(&editable(&self.effective().await?))?
        } else {
            source
        };
        self.audit(
            a,
            AuditEvent::ConfigWrite,
            target,
            &format!("{} -> {}", rev, hash(&current)),
        )
        .await?;
        Ok(json!({"revision":hash(&current),"yaml":current,"valid":true}))
    }
}
