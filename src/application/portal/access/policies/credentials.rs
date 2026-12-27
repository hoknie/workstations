use crate::portal::audit_event::AuditEvent;
use crate::portal::audit_outcome::AuditOutcome;
use crate::portal::{Portal, now};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub(in crate::portal::access) fn random() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub(in crate::portal::access) fn hash(s: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(s.as_bytes()))
}

pub(in crate::portal::access) fn duration(settings: &Value, key: &str, default: i64) -> i64 {
    settings["sessions"][key]
        .as_i64()
        .filter(|n| (1..=31536000).contains(n))
        .unwrap_or(default)
}

pub(crate) async fn bootstrap(p: &Portal) -> Result<String> {
    ensure!(p.configuration.team, "bootstrap requires an organization");
    let token = random();
    p.audit(
        &super::super::Actor::root(),
        AuditEvent::Bootstrap,
        "owner",
        AuditOutcome::Issued,
    )
    .await?;
    p.db.put(
        RecordKind::Bootstrap,
        "owner",
        &json!({"id":"owner","digest":hash(&token),"expires":now()+600}),
    )
    .await?;
    Ok(format!("{}/#bootstrap={token}", p.configuration.origin))
}

pub(in crate::portal::access) async fn consume(
    p: &Portal,
    kind: RecordKind,
    key: &str,
) -> Result<Value> {
    let record =
        p.db.take(kind, key)
            .await?
            .ok_or_else(|| anyhow::anyhow!("unknown credential"))?;
    ensure!(
        record["expires"].as_i64().unwrap_or_default() > now(),
        "credential expired"
    );
    Ok(record)
}
