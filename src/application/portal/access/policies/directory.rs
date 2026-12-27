use super::super::Actor;
use super::super::admin_kind::AdminKind;
use crate::portal::Portal;
use crate::portal::access::policies::directory_view::DirectoryView;
use anyhow::{Result, ensure};
use authorization::{Action, BuiltinRole, valid_grants};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};

pub(in crate::portal::access) fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

pub(in crate::portal::access) fn key(v: &Value) -> Result<&str> {
    v["id"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 255 && !s.chars().any(char::is_control))
        .ok_or_else(|| anyhow::anyhow!("invalid identifier"))
}

pub(in crate::portal::access) fn configured<'a>(
    settings: &'a Value,
    kind: AdminKind,
    id: &str,
) -> Option<&'a Value> {
    settings[kind.as_ref()]
        .as_array()?
        .iter()
        .find(|item| item["id"] == id)
}

// A declared identity, role or group always shadows a stored UI entry with the same id.
pub(in crate::portal::access) async fn user(
    p: &Portal,
    settings: &Value,
    subject: &str,
) -> Result<Option<Value>> {
    let entry = match configured(settings, AdminKind::Users, subject) {
        Some(user) => Some(user.clone()),
        None => p.db.get(RecordKind::Users, subject).await?,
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
pub(in crate::portal::access) async fn resolve(
    directory: DirectoryView<'_>,
    user: &Value,
    external: &Value,
) -> Result<Actor> {
    let subject = key(user)?;
    let service = user["service"] == true;
    let mut rules = Vec::new();
    let mut roles = Vec::new();
    let groups = directory.list(AdminKind::Groups).await?;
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
    let custom = directory.list(AdminKind::Roles).await?;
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
            super::super::credentials::hash(
                directory.settings["oidc"]["issuer"]
                    .as_str()
                    .unwrap_or_default()
            )
        )
    };
    let mut actor = Actor {
        id,
        name: user["name"].as_str().unwrap_or(subject).to_owned(),
        owner: owner && !service,
        admin: false,
        rules: rules
            .iter()
            .map(authorization::AuthorizationRule::decode)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| anyhow::anyhow!("invalid authorization rule"))?,
        authentication: Default::default(),
    };
    actor.admin = actor.allowed("", "", "", authorization::Action::Admin);
    Ok(actor)
}
