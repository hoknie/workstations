use super::{
    Actor,
    credentials::{consume, hash},
    directory::{self, key},
    oidc, session,
};
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

pub(super) async fn finish(p: &Portal, cookie: &str, params: &Value) -> Result<String> {
    ensure!(p.team, "organization required");
    let state = params["state"].as_str().context("missing state")?;
    let pending = consume(p, "oidc_state", &hash(state)).await?;
    ensure!(pending["browser"] == hash(cookie), "unknown browser");
    let claims = oidc::exchange(
        p,
        &pending,
        params["code"].as_str().context("missing code")?,
    )
    .await?;
    let _lock = p.edit.lock().await;
    let settings = p.settings()?;
    let cfg = &settings["oidc"];
    ensure!(
        claims["iss"] == cfg["issuer"] && cfg["client_id"] == pending["client_id"],
        "identity configuration changed"
    );
    let subject = claims["sub"].as_str().context("no subject")?;
    let groups = &claims[cfg["groups_claim"].as_str().unwrap_or("groups")];
    if let Some(digest) = pending["bootstrap"].as_str() {
        ensure!(
            directory::configured(&settings, "users", subject).is_none(),
            "managed in YAML"
        );
        ensure!(
            p.db.get("bootstrap", "owner")
                .await?
                .is_some_and(|r| r["digest"] == digest),
            "invalid bootstrap"
        );
        let grant = consume(p, "bootstrap", "owner").await?;
        ensure!(grant["digest"] == digest, "bootstrap rotated");
        let owner = json!({"id":subject,"issuer":cfg["issuer"],"name":claims["name"],"roles":[authorization::BuiltinRole::Owner]});
        key(&owner)?;
        p.audit(&Actor::root(), "bootstrap", subject, "accepted")
            .await?;
        // Recovery must not upgrade previously issued or compromised sessions.
        session::revoke_for_user(p, subject).await?;
        p.db.put("users", subject, &owner).await?;
    } else if let Some(digest) = pending["invite"].as_str() {
        let invite =
            p.db.list("invitations")
                .await?
                .into_iter()
                .find(|i| i["digest"] == digest)
                .context("invalid invitation")?;
        ensure!(
            invite["disabled"] != true
                && claims["email_verified"] == true
                && claims["email"].is_string()
                && claims["email"] == invite["email"]
                && invite["issuer"] == cfg["issuer"],
            "invitation mismatch"
        );
        let invite = consume(p, "invitations", key(&invite)?).await?;
        ensure!(invite["digest"] == digest, "invitation changed");
        let account = json!({"id":subject,"issuer":cfg["issuer"],"name":claims["name"],"roles":invite["roles"]});
        let mut account = account;
        for k in ["groups", "grants"] {
            if let Some(v) = invite.get(k) {
                account[k] = v.clone();
            }
        }
        key(&account)?;
        ensure!(
            directory::configured(&settings, "users", subject).is_none()
                && p.db.insert("users", subject, &account).await?,
            "account exists"
        );
    }
    let member = match directory::user(p, &settings, subject).await? {
        Some(user) => user,
        None => {
            ensure!(
                cfg["auto_join"] == true
                    && !p
                        .db
                        .get("removed_users", subject)
                        .await?
                        .is_some_and(|v| v["issuer"] == cfg["issuer"]),
                "invitation required"
            );
            let user =
                json!({"id":subject,"issuer":cfg["issuer"],"name":claims["name"],"roles":[]});
            key(&user)?;
            ensure!(
                p.db.insert("users", subject, &user).await?,
                "membership changed"
            );
            user
        }
    };
    let actor = directory::resolve(p, &settings, &member, groups).await?;
    let auth_time = claims["auth_time"].as_i64().unwrap_or(now()).min(now());
    p.audit(&actor, "login", "oidc", "accepted").await?;
    session::issue(p, &settings, &member, groups, auth_time, None).await
}

pub(super) async fn redeem(p: &Portal, code: &str) -> Result<Value> {
    ensure!(p.team, "organization required");
    let ticket = consume(p, "pair", &hash(code)).await?;
    let parent = ticket["session"].as_str().context("missing parent")?;
    let actor = session::current(p, parent).await?;
    let original =
        p.db.get("sessions", parent)
            .await?
            .context("expired session")?;
    ensure!(original["parent"].is_null(), "already delegated");
    let settings = p.settings()?;
    let member = json!({"id":original["user"],"name":actor.name});
    p.audit(&actor, "pair", "session", "accepted").await?;
    let token = session::issue(
        p,
        &settings,
        &member,
        &original["groups"],
        original["authenticated"].as_i64().unwrap_or_default(),
        Some(parent),
    )
    .await?;
    Ok(json!({"token":token}))
}
