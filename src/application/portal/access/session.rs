use super::{
    Actor,
    credentials::{duration, hash, random},
    directory::{resolve, user},
};
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

pub(super) async fn issue(
    p: &Portal,
    settings: &Value,
    identity: &Value,
    groups: &Value,
    authenticated: i64,
    parent: Option<&str>,
) -> Result<String> {
    let token = random();
    let id = hash(&token);
    let time = now();
    let expires = time + duration(settings, "lifetime", 86400);
    let data = json!({"id":id,"issuer":settings["oidc"]["issuer"],"client_id":settings["oidc"]["client_id"],
        "user":identity["id"],"name":identity["name"],"groups":groups,"created":time,"authenticated":authenticated,
        "expires":expires,"parent":parent});
    ensure!(
        p.db.insert(RecordKind::Sessions, &id, &data).await?,
        "duplicate session"
    );
    Ok(token)
}

async fn touch(p: &Portal, settings: &Value, id: &str, active: bool) -> Result<Value> {
    let s =
        p.db.get(RecordKind::Sessions, id)
            .await?
            .context("unknown session")?;
    let created = s["created"].as_i64().unwrap_or_default();
    let last =
        p.db.get(RecordKind::Touch, id)
            .await?
            .as_ref()
            .and_then(|v| v["last_used"].as_i64())
            .unwrap_or(created);
    let time = now();
    ensure!(
        s["issuer"].is_string()
            && s["issuer"] == settings["oidc"]["issuer"]
            && s["client_id"] == settings["oidc"]["client_id"]
            && s["expires"].as_i64().unwrap_or_default() > time
            && created + duration(settings, "lifetime", 86400) > time
            && last + duration(settings, "idle", 7200) > time,
        "invalid or expired session"
    );
    // Touch separately so concurrent logout can never be undone by a stale request.
    if active && time > last {
        p.db.put(RecordKind::Touch, id, &json!({"id":id,"last_used":time}))
            .await?;
    }
    Ok(s)
}

pub(super) async fn current(p: &Portal, id: &str) -> Result<Actor> {
    resolve_session(p, id, true).await
}

async fn resolve_session(p: &Portal, id: &str, active: bool) -> Result<Actor> {
    let settings = p.settings()?;
    let s = touch(p, &settings, id, active).await?;
    if let Some(parent) = s["parent"].as_str() {
        let original = touch(p, &settings, parent, active).await?;
        ensure!(original["user"] == s["user"], "invalid delegation");
    }
    let subject = s["user"].as_str().context("invalid subject")?;
    let member = user(p, &settings, subject)
        .await?
        .context("membership removed")?;
    let mut actor = resolve(p, &settings, &member, &s["groups"]).await?;
    actor.session = Some(id.to_owned());
    actor.fresh_until =
        s["authenticated"].as_i64().unwrap_or_default() + duration(&settings, "reauth", 900);
    Ok(actor)
}

pub(crate) async fn authenticate(p: &Portal, token: &str) -> Result<Actor> {
    bearer(p, token, true).await
}

pub(crate) async fn authenticate_passive(p: &Portal, token: &str) -> Result<Actor> {
    bearer(p, token, false).await
}

async fn bearer(p: &Portal, token: &str, active: bool) -> Result<Actor> {
    ensure!(
        !token.is_empty() && token.len() <= 512,
        "authentication required"
    );
    if !p.team {
        ensure!(
            bool::from(token.as_bytes().ct_eq(p.token.as_bytes())),
            "invalid token"
        );
        return Ok(Actor::root());
    }
    if let Some(raw) = token.strip_prefix("svc.") {
        let (id, secret) = raw.split_once('.').context("invalid token")?;
        let doc =
            p.db.get(RecordKind::Tokens, id)
                .await?
                .context("unknown service")?;
        let digest = doc["digest"].as_str().context("invalid token")?;
        ensure!(
            doc["disabled"] != true
                && doc["expires"].as_i64().unwrap_or_default() > now()
                && bool::from(hash(secret).as_bytes().ct_eq(digest.as_bytes())),
            "expired or invalid token"
        );
        if active {
            p.db.put(RecordKind::Touch, id, &json!({"id":id,"last_used":now()}))
                .await?;
        }
        return resolve(p, &p.settings()?, &doc, &Value::Null).await;
    }
    resolve_session(p, &hash(token), active).await
}

pub(super) async fn revoke_for_user(p: &Portal, subject: &str) -> Result<()> {
    for s in p.db.list(RecordKind::Sessions).await? {
        if s["user"] == subject {
            let id = super::directory::key(&s)?;
            p.db.remove(RecordKind::Sessions, id).await?;
            p.db.remove(RecordKind::Touch, id).await?;
        }
    }
    Ok(())
}
