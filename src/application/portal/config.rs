use super::{Actor, Portal, now, registry};
use crate::portal::PortalError;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use infrastructure::portal::private_write;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
use workspaces::text;

fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn editable(v: &Value) -> Value {
    let mut out = json!({"version":1});
    for k in ["organization", "intervals", "notifications"] {
        if !v[k].is_null() {
            out[k] = v[k].clone()
        }
    }
    out
}
fn mask(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let name = k.to_ascii_lowercase();
                if [
                    "password",
                    "token",
                    "secret",
                    "key",
                    "credential",
                    "env",
                    "command",
                    "run",
                    "hooks",
                    "url",
                    "script",
                    "vars",
                    "api_key",
                    "arguments",
                ]
                .iter()
                .any(|part| name.contains(part))
                {
                    *v = json!("***")
                } else {
                    mask(v)
                }
            }
        }
        Value::Array(list) => {
            for v in list {
                mask(v)
            }
        }
        Value::String(s) if s.contains("://") && s.contains('@') => *s = "***".to_owned(),
        _ => {}
    }
}
pub async fn handle(
    p: &Portal,
    a: &Actor,
    id: Option<&str>,
    history: bool,
    body: Option<&Value>,
) -> Result<Value> {
    let _edit = p.edit.lock().await;
    let target = id.unwrap_or("");
    let kind = format!("revision:{target}");
    ensure!(
        a.allowed(target, "", "", authorization::Action::Config)
            && (if id.is_some() {
                p.settings()?["workspace_edit"] == true
                    && a.allowed(target, "", "", authorization::Action::ConfigEdit)
                    && a.allowed(target, "", "", authorization::Action::Reveal)
            } else {
                a.admin && a.allowed("", "", "", authorization::Action::Settings)
            }),
        PortalError::ConfigurationAccessDenied
    );
    ensure!(a.recent(), PortalError::SignInAgain);
    if history {
        let mut rows = p.db.list(&kind).await?;
        rows.sort_by_key(|row| std::cmp::Reverse(row["created"].as_i64()));
        for row in &mut rows {
            row.as_object_mut().unwrap().remove("source");
        }
        return Ok(json!(rows));
    }
    let file = if let Some(id) = id {
        let e = registry::entry(p, a, id).await?;
        let path = PathBuf::from(e["path"].as_str().context("local files only")?);
        ensure!(path == path.canonicalize()?, "workspace must be relinked");
        Some(path)
    } else {
        None
    };
    let previous = if let Some(path) = &file {
        fs::read_to_string(path)?
    } else {
        yaml_serde::to_string(&editable(&p.effective().await?))?
    };
    let rev = hash(&previous);
    let Some(q) = body else {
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
        let stored = p.db.get(&kind, r).await?.context("unknown revision")?;
        text(&stored["source"]).to_owned()
    } else {
        q["yaml"].as_str().context("missing yaml")?.to_string()
    };
    let doc = if let Some(path) = &file {
        let next = ::config::validate_workspace_text(path, source.as_bytes())?;
        workspaces::validate(&next)?;
        next
    } else {
        let next: Value = yaml_serde::from_str(&source)?;
        ::config::validate_portal(&next)?;
        ensure!(editable(&next) == next, "protected YAML settings");
        next
    };
    if q["check"] == true {
        return Ok(json!({"valid":true}));
    }
    let mut old: Value = yaml_serde::from_str(&previous).unwrap_or(Value::Null);
    mask(&mut old);
    let version = json!({"revision":rev,"actor":a.id,"created":now(),"yaml":yaml_serde::to_string(&old)?,"source":previous});
    p.audit(a, AuditEvent::ConfigWrite, target, AuditOutcome::Requested)
        .await?;
    p.db.put(&kind, &rev, &version).await?;
    if let Some(path) = file {
        let _lock = infrastructure::providers::application_state::ApplicationState::load(
            &path,
            None,
            workspaces::RunMode::Development,
            Default::default(),
        )?
        .lock()?;
        ensure!(
            fs::read_to_string(&path)? == previous,
            PortalError::RevisionConflict
        );
        private_write(&path, source.as_bytes())?;
    } else {
        p.db.put(RecordKind::Settings, "overlay", &doc).await?;
    }
    let current = if id.is_none() {
        yaml_serde::to_string(&editable(&p.effective().await?))?
    } else {
        source
    };
    p.audit(
        a,
        AuditEvent::ConfigWrite,
        target,
        &format!("{} -> {}", rev, hash(&current)),
    )
    .await?;
    Ok(json!({"revision":hash(&current),"yaml":current,"valid":true}))
}
