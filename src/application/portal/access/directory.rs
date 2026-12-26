use super::Actor;
use super::admin_kind::AdminKind;
use crate::portal::Portal;
use anyhow::{Result, ensure};
use authorization::{Action, BuiltinRole, valid_grants};
use serde_json::{Value, json};
use strum::VariantArray;

pub(super) fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

pub(super) fn key(v: &Value) -> Result<&str> {
    v["id"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 255 && !s.chars().any(char::is_control))
        .ok_or_else(|| anyhow::anyhow!("invalid identifier"))
}

pub(super) fn configured<'a>(settings: &'a Value, kind: &str, id: &str) -> Option<&'a Value> {
    settings[kind]
        .as_array()?
        .iter()
        .find(|item| item["id"] == id)
}

// A declared identity, role or group always shadows a stored UI entry with the same id.
pub(super) async fn list(p: &Portal, settings: &Value, kind: AdminKind) -> Result<Vec<Value>> {
    let mut entries = p.db.list(kind.as_ref()).await?;
    if matches!(
        kind,
        AdminKind::Users | AdminKind::Groups | AdminKind::Roles
    ) {
        entries.retain(|r| {
            configured(
                settings,
                kind.as_ref(),
                r["id"].as_str().unwrap_or_default(),
            )
            .is_none()
        });
        for mut row in settings[kind.as_ref()]
            .as_array()
            .into_iter()
            .flatten()
            .cloned()
        {
            key(&row)?;
            row["source"] = json!("yaml");
            entries.push(row);
        }
    }
    if kind == AdminKind::Roles {
        for id in BuiltinRole::VARIANTS {
            entries.push(
                json!({"id":id,"name":id,"grants":[{"allow":id.grants()}],"source":"builtin"}),
            );
        }
    }
    Ok(entries)
}

pub(super) async fn user(p: &Portal, settings: &Value, subject: &str) -> Result<Option<Value>> {
    let entry = match configured(settings, "users", subject) {
        Some(user) => Some(user.clone()),
        None => p.db.get("users", subject).await?,
    };
    if let Some(v) = &entry {
        ensure!(
            v["disabled"] != true
                && (v["issuer"].is_null() || v["issuer"] == settings["oidc"]["issuer"]),
            "account disabled"
        );
    }
    Ok(entry)
}

fn push_grants(rules: &mut Vec<Value>, entry: &Value, source: &str) -> Result<()> {
    if let Some(grants) = entry.get("grants") {
        ensure!(valid_grants(grants), "invalid grants");
        for mut grant in grants.as_array().into_iter().flatten().cloned() {
            grant["source"] = json!(source);
            rules.push(grant);
        }
    }
    Ok(())
}

// Resolve role references for every authenticated request. Never cache issued grants on a session.
pub(super) async fn resolve(
    p: &Portal,
    settings: &Value,
    user: &Value,
    external: &Value,
) -> Result<Actor> {
    let subject = key(user)?;
    let service = user["service"] == true;
    let mut rules = Vec::new();
    let mut roles = Vec::new();
    let groups = list(p, settings, AdminKind::Groups).await?;
    for group in &groups {
        let id = key(group)?;
        if strings(&user["groups"]).any(|g| g == id)
            || (!service && strings(&group["external"]).any(|g| strings(external).any(|x| x == g)))
        {
            let source = format!("group:{id}");
            push_grants(&mut rules, group, &source)?;
            roles.extend(strings(&group["roles"]).map(|r| (r, source.clone())));
        }
    }
    push_grants(&mut rules, user, "account")?;
    roles.extend(strings(&user["roles"]).map(|r| (r, "account".into())));
    let custom = list(p, settings, AdminKind::Roles).await?;
    let mut owner = false;
    for (role, source) in roles {
        let source = format!("{source}/{role}");
        if let Ok(role) = role.parse::<BuiltinRole>() {
            owner |= role == BuiltinRole::Owner;
            rules.push(json!({"source":source,"allow":role.grants()}));
        } else {
            let entry = custom
                .iter()
                .find(|r| r["id"] == role)
                .ok_or_else(|| anyhow::anyhow!("missing role"))?;
            push_grants(&mut rules, entry, &source)?;
        }
    }
    if service {
        rules.push(json!({"source":"service","deny":Action::RESTRICTED}));
    }
    let id = if service {
        format!("service:{}", user["account"].as_str().unwrap_or(subject))
    } else {
        format!(
            "oidc:{}:{subject}",
            super::credentials::hash(settings["oidc"]["issuer"].as_str().unwrap_or_default())
        )
    };
    let mut actor = Actor {
        id,
        name: user["name"].as_str().unwrap_or(subject).to_owned(),
        owner: owner && !service,
        admin: false,
        rules,
        fresh_until: 0,
        session: None,
        local: false,
    };
    actor.admin = actor.allowed("", "", "", authorization::Action::Admin);
    Ok(actor)
}
