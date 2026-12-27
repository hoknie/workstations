use super::{
    Actor,
    credentials::{duration, hash, random},
    directory::{resolve, user},
};
use crate::portal::access::policies::directory_view::DirectoryView;
use crate::portal::access::session_grant::SessionGrant;
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

pub(super) async fn issue(p: &Portal, settings: &Value, grant: SessionGrant<'_>) -> Result<String> {
    let token = random();
    let id = hash(&token);
    let data = grant.record(&id, settings, now());
    ensure!(
        p.db.insert(RecordKind::Sessions, &id, &data).await?,
        "duplicate session"
    );
    Ok(token)
}

pub(super) async fn current(p: &Portal, id: &str) -> Result<Actor> {
    resolve_session(p, id, true).await
}

async fn resolve_session(p: &Portal, id: &str, active: bool) -> Result<Actor> {
    let settings = p.settings().await?;
    let directory = DirectoryView {
        portal: p,
        settings: &settings,
    };
    let s = directory.touch(id, active).await?;
    if let Some(parent) = s["parent"].as_str() {
        let original = directory.touch(parent, active).await?;
        ensure!(original["user"] == s["user"], "invalid delegation");
    }
    let subject = s["user"].as_str().context("invalid subject")?;
    let member = user(p, &settings, subject)
        .await?
        .context("membership removed")?;
    let mut actor = resolve(directory, &member, &s["groups"]).await?;
    actor.authentication.session = Some(id.to_owned());
    actor.authentication.fresh_until =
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
    if !p.configuration.team {
        ensure!(
            bool::from(token.as_bytes().ct_eq(p.configuration.token.as_bytes())),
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
        return resolve(
            DirectoryView {
                portal: p,
                settings: &p.settings().await?,
            },
            &doc,
            &Value::Null,
        )
        .await;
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
