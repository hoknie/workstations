pub(super) use super::policies::overview::{overview, rows};
use super::{Actor, directory::strings, effective::effective};
use super::{admin_action::AdminAction, admin_kind::AdminKind};

use crate::portal::Portal;
use crate::portal::access::policies::directory_view::DirectoryView;
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use anyhow::{Context, Result, ensure};
use authorization::valid_grants;

use serde_json::{Value, json};

fn validate(value: &Value) -> Result<()> {
    for key in ["roles", "groups", "external"] {
        if let Some(items) = value.get(key) {
            ensure!(
                items
                    .as_array()
                    .is_some_and(|a| a.len() == strings(items).count()),
                "expected string list"
            );
        }
    }
    ensure!(
        value.get("grants").is_none_or(valid_grants),
        "invalid grants"
    );
    Ok(())
}

pub(super) fn scrub(value: &Value) -> Result<Value> {
    validate(value)?;
    ensure!(
        value.get("disabled").is_none_or(Value::is_boolean),
        "invalid disabled flag"
    );
    let mut item = json!({});
    for k in [
        "id", "name", "roles", "groups", "grants", "external", "disabled",
    ] {
        if let Some(v) = value.get(k) {
            item[k] = v.clone();
        }
    }
    Ok(item)
}

pub(crate) async fn manage(p: &Portal, actor: &Actor, input: &Value) -> Result<Value> {
    let Ok(kind) = input["kind"]
        .as_str()
        .context("missing kind")?
        .parse::<AdminKind>()
    else {
        p.audit(actor, AuditEvent::Admin, "access", AuditOutcome::Denied)
            .await?;
        anyhow::bail!("access denied")
    };
    let action = input["action"]
        .as_str()
        .context("missing action")?
        .parse::<AdminAction>()
        .context("bad request")?;
    let v = &input["value"];
    if !kind.permitted(actor) {
        p.audit(actor, AuditEvent::Admin, "access", AuditOutcome::Denied)
            .await?;
        anyhow::bail!("access denied")
    }
    if action == AdminAction::List {
        return Ok(json!(
            rows(
                DirectoryView {
                    portal: p,
                    settings: &p.settings().await?
                },
                kind,
                None
            )
            .await?
        ));
    }
    if action == AdminAction::Effective && kind == AdminKind::Users {
        return effective(p, &p.settings().await?, v).await;
    }
    ensure!(
        matches!(
            action,
            AdminAction::Save | AdminAction::Remove | AdminAction::Rotate
        ),
        "bad request"
    );
    let target = format!("{kind}/{}", v["id"].as_str().unwrap_or("new"));
    p.audit(actor, action.as_ref(), &target, AuditOutcome::Pending)
        .await?;
    let result = p.change_access(actor, kind, action, v).await;
    p.audit(
        actor,
        action.as_ref(),
        &target,
        if result.is_ok() {
            AuditOutcome::Succeeded
        } else {
            AuditOutcome::Failed
        },
    )
    .await?;
    result
}
