use super::{Actor, credentials::hash, oidc};
use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use crate::portal::{Portal, now};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use infrastructure::portal::private_write;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

async fn authorize(p: &Portal, code: &str) -> Result<()> {
    ensure!(p.configuration.team, "not an organization");
    let state =
        p.db.get(RecordKind::Bootstrap, "owner")
            .await?
            .context("missing bootstrap")?;
    let expected = state["digest"].as_str().context("invalid bootstrap")?;
    ensure!(
        state["expires"].as_i64().unwrap_or_default() > now()
            && bool::from(expected.as_bytes().ct_eq(hash(code).as_bytes())),
        "invalid bootstrap"
    );
    Ok(())
}

// Only a short-lived bootstrap capability may initialize the provider. Do not
// let browser-supplied strings select host files, secret handles or env vars.
pub(super) async fn configure(p: &Portal, input: &Value) -> Result<Value> {
    let code = input["bootstrap"].as_str().context("missing bootstrap")?;
    authorize(p, code).await?;
    let redirect = format!("{}/api/portal/callback", p.configuration.origin);
    let configured = p.settings().await?["oidc"].is_object();
    let Some(raw) = input.get("oidc") else {
        return Ok(json!({"configured":configured,"redirect_uri":redirect}));
    };
    ensure!(!configured, "already configured");
    let issuer = raw["issuer"].as_str().context("missing issuer")?;
    let client = raw["client_id"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .context("missing client id")?;
    let mut cfg = json!({"issuer":issuer,"client_id":client,"auto_join":false});
    for key in ["scope", "groups_claim"] {
        if let Some(value) = raw[key].as_str().filter(|s| !s.trim().is_empty()) {
            cfg[key] = json!(value);
        }
    }
    let _ = oidc::discover(issuer).await?;
    let _lock = p.lifecycle.edit.lock().await;
    authorize(p, code).await?;
    let path = p.configuration.home.join("oidc.json");
    ensure!(
        p.settings().await?["oidc"].is_null() && !path.try_exists()?,
        "already configured"
    );
    if let Some(secret) = raw["client_secret"].as_str().filter(|s| !s.is_empty()) {
        cfg["client_secret"] = json!(p.save_secret(secret).await?);
    }
    p.audit(
        &Actor::root(),
        AuditEvent::Bootstrap,
        "oidc",
        AuditOutcome::Requested,
    )
    .await?;
    let ciphertext = p.db.encrypt("oidc", &serde_json::to_vec(&cfg)?)?;
    infrastructure::portal::blocking(move || private_write(&path, ciphertext.as_bytes())).await?;
    p.audit(
        &Actor::root(),
        AuditEvent::Bootstrap,
        "oidc",
        AuditOutcome::Succeeded,
    )
    .await?;
    Ok(json!({"configured":true,"redirect_uri":redirect}))
}
