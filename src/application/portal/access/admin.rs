use super::{
    Actor,
    credentials::{duration, hash, random},
    directory::{configured, key, list, resolve, strings, user},
};
use super::{admin_action::AdminAction, admin_kind::AdminKind};
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use authorization::{Action, BuiltinRole, valid_grants};
use serde_json::{Value, json};
use strum::VariantArray;
use uuid::Uuid;

fn permit(actor: &Actor, kind: AdminKind) -> bool {
    actor.admin && actor.allowed("", "", "", kind.permission())
}

pub(super) async fn rows(
    p: &Portal,
    cfg: &Value,
    kind: AdminKind,
    only: Option<&str>,
) -> Result<Vec<Value>> {
    let mut data = list(p, cfg, kind).await?;
    if let Some(subject) = only {
        data.retain(|r| r["user"] == subject);
    }
    for row in &mut data {
        let touch = if matches!(kind, AdminKind::Sessions | AdminKind::Tokens) {
            p.db.get("touch", key(row)?).await?
        } else {
            None
        };
        if let Some(map) = row.as_object_mut() {
            map.remove("digest");
            map.remove("parent");
            if kind == AdminKind::Sessions {
                map.remove("groups");
            }
            if let Some(value) = touch {
                map.insert("last_used".into(), value["last_used"].clone());
            }
        }
    }
    Ok(data)
}

pub(super) async fn overview(p: &Portal, actor: &Actor) -> Result<Value> {
    ensure!(actor.admin, "access denied");
    let mut result = json!({"actions": Action::assignable()});
    let cfg = p.settings()?;
    for &kind in AdminKind::VARIANTS {
        if permit(actor, kind) {
            result[kind.as_ref()] = json!(rows(p, &cfg, kind, None).await?);
        }
    }
    Ok(result)
}

async fn effective(p: &Portal, cfg: &Value, input: &Value) -> Result<Value> {
    let subject = key(input)?;
    let account = user(p, cfg, subject).await?.context("unknown user")?;
    let last =
        p.db.list("sessions")
            .await?
            .into_iter()
            .filter(|v| {
                v["user"] == subject
                    && v["issuer"] == cfg["oidc"]["issuer"]
                    && v["expires"].as_i64().is_some_and(|e| e > now())
            })
            .max_by_key(|v| v["created"].as_i64());
    let external = last.map(|s| s["groups"].clone()).unwrap_or_default();
    let actor = resolve(p, cfg, &account, &external).await?;
    let attr = |key: &str| input[key].as_str().unwrap_or_default();
    let d = actor.decision(
        attr("workspace"),
        attr("profile"),
        attr("resource"),
        attr("action"),
    );
    Ok(json!({"allowed":d.allowed(),"allowed_by":d.allowed_by,"denied_by":d.denied_by}))
}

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

fn scrub(value: &Value) -> Result<Value> {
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

async fn change(
    p: &Portal,
    actor: &Actor,
    kind: AdminKind,
    action: AdminAction,
    value: &Value,
) -> Result<Value> {
    ensure!(actor.recent(), "sign in again");
    let _guard = p.edit.lock().await;
    // Re-resolve after waiting for another administrator's edit to finish.
    let checked;
    let actor = if let Some(session) = &actor.session {
        checked = super::session::current(p, session).await?;
        ensure!(permit(&checked, kind) && checked.recent(), "access denied");
        &checked
    } else {
        ensure!(actor.local, "session required");
        actor
    };
    let cfg = p.settings()?;
    let id = if matches!(kind, AdminKind::Tokens | AdminKind::Invitations)
        && action == AdminAction::Save
    {
        Uuid::new_v4().to_string()
    } else {
        key(value)?.to_owned()
    };
    ensure!(
        configured(&cfg, kind.as_ref(), &id).is_none()
            && (kind != AdminKind::Roles || id.parse::<BuiltinRole>().is_err()),
        "managed by configuration"
    );
    let previous = p.db.get(kind.as_ref(), &id).await?;
    if !actor.owner {
        for entry in previous.iter().chain([value]) {
            super::delegation::authorize(p, &cfg, actor, entry).await?;
        }
    }
    if action == AdminAction::Remove {
        if kind == AdminKind::Users {
            // Keep a tombstone so auto-join cannot re-admit an explicitly removed subject.
            p.db.put(
                "removed_users",
                &id,
                &json!({"issuer":cfg["oidc"]["issuer"]}),
            )
            .await?;
        }
        p.db.remove(kind.as_ref(), &id).await?;
        if kind == AdminKind::Users {
            super::session::revoke_for_user(p, &id).await?;
        } else if matches!(kind, AdminKind::Sessions | AdminKind::Tokens) {
            for s in p.db.list("sessions").await? {
                if kind == AdminKind::Sessions && s["parent"] == id {
                    p.db.remove("sessions", key(&s)?).await?;
                }
            }
            p.db.remove("touch", &id).await?;
        }
        return Ok(json!({}));
    }
    ensure!(
        kind != AdminKind::Sessions
            && (action == AdminAction::Save
                || (kind == AdminKind::Tokens && action == AdminAction::Rotate)),
        "unknown action"
    );
    let mut item = if action == AdminAction::Rotate {
        previous.context("unknown token")?
    } else {
        scrub(value)?
    };
    item["id"] = json!(id);
    let mut result = json!({"id":id});
    match kind {
        AdminKind::Roles => ensure!(valid_grants(&item["grants"]), "missing grants"),
        AdminKind::Users => item["issuer"] = cfg["oidc"]["issuer"].clone(),
        AdminKind::Invitations => {
            ensure!(
                value["email"].as_str().is_some_and(|s| s.contains('@')),
                "invalid email"
            );
            let secret = random();
            item["digest"] = json!(hash(&secret));
            item["issuer"] = cfg["oidc"]["issuer"].clone();
            item["email"] = value["email"].clone();
            item["expires"] = json!(now() + duration(&cfg, "invitation", 604800));
            result["link"] = json!(format!("{}/#invite={secret}", p.origin));
        }
        AdminKind::Tokens => {
            if action == AdminAction::Save {
                let account = value["account"].as_str().unwrap_or(&id);
                ensure!(
                    !account.is_empty()
                        && account.len() <= 128
                        && account
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
                    "invalid account"
                );
                ensure!(
                    account == id || actor.owner,
                    "owner required for named accounts"
                );
                item["account"] = json!(account);
            }
            let secret = random();
            item["digest"] = json!(hash(&secret));
            item["service"] = json!(true);
            let expiry = value["expires"].as_i64().unwrap_or(now() + 30 * 86400);
            ensure!(
                expiry > now() && expiry <= now() + 365 * 86400,
                "invalid expiration"
            );
            item["expires"] = json!(expiry);
            result["secret"] = json!(format!("svc.{id}.{secret}"));
        }
        _ => {}
    }
    p.db.put(kind.as_ref(), &id, &item).await?;
    if kind == AdminKind::Users {
        p.db.remove("removed_users", &id).await?;
        if item["disabled"] == true {
            super::session::revoke_for_user(p, &id).await?;
        }
    }
    Ok(result)
}

pub(crate) async fn manage(p: &Portal, actor: &Actor, input: &Value) -> Result<Value> {
    let Ok(kind) = input["kind"]
        .as_str()
        .context("missing kind")?
        .parse::<AdminKind>()
    else {
        p.audit(actor, "admin", "access", "denied").await?;
        anyhow::bail!("access denied")
    };
    let action = input["action"]
        .as_str()
        .context("missing action")?
        .parse::<AdminAction>()
        .context("bad request")?;
    let v = &input["value"];
    if !permit(actor, kind) {
        p.audit(actor, "admin", "access", "denied").await?;
        anyhow::bail!("access denied")
    }
    if action == AdminAction::List {
        return Ok(json!(rows(p, &p.settings()?, kind, None).await?));
    }
    if action == AdminAction::Effective && kind == AdminKind::Users {
        return effective(p, &p.settings()?, v).await;
    }
    ensure!(
        matches!(
            action,
            AdminAction::Save | AdminAction::Remove | AdminAction::Rotate
        ),
        "bad request"
    );
    let target = format!("{kind}/{}", v["id"].as_str().unwrap_or("new"));
    p.audit(actor, action.as_ref(), &target, "pending").await?;
    let result = change(p, actor, kind, action, v).await;
    p.audit(
        actor,
        action.as_ref(),
        &target,
        if result.is_ok() {
            "succeeded"
        } else {
            "failed"
        },
    )
    .await?;
    result
}
