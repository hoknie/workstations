use super::super::{Actor, Portal, now};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

pub(super) async fn issue(p: &Portal, user: &Actor, requested: &Value) -> Result<Value> {
    ensure!(
        p.team
            && user.admin
            && user.recent()
            && user.allowed("", "", "", authorization::Action::Tokens),
        "access denied"
    );
    let name = requested["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 120)
        .context("name required")?;
    let id = Uuid::new_v4().to_string();
    let mut entry = json!({"name":name,"id":id,"server_id":id,"reverse":true});
    for field in [
        "owner",
        "environment",
        "platform",
        "description",
        "criticality",
    ] {
        if let Some(value) = requested[field].as_str().filter(|v| v.len() <= 1024) {
            entry[field] = json!(value);
        }
    }
    let token = format!("join.{}.{}", id, Uuid::new_v4().simple());
    let expires = now() + 600;
    p.audit(user, "enrollment.issue", &id, "pending").await?;
    ensure!(
        p.db.insert(
            "enrollment",
            &id,
            &json!({"id":id,"digest":hash(&token),"expires":expires,"workspace":entry})
        )
        .await?,
        "ticket already exists"
    );
    p.audit(user, "enrollment.issue", &id, "succeeded").await?;
    Ok(json!({"id":id,"token":token,"expires":expires}))
}

fn ticket_id<'a>(token: &'a str, kind: &str) -> Result<&'a str> {
    let mut parts = token.split('.');
    ensure!(parts.next() == Some(kind), "invalid ticket");
    let id = parts.next().context("missing ticket")?;
    Uuid::parse_str(id)?;
    Ok(id)
}

pub(super) async fn redeem(p: &Portal, token: &str) -> Result<Value> {
    ensure!(p.team, "not an organization");
    let id = ticket_id(token, "join")?;
    let _edit = p.edit.lock().await;
    let record =
        p.db.get("enrollment", id)
            .await?
            .context("invalid ticket")?;
    ensure!(
        record["expires"].as_i64().unwrap_or(0) > now()
            && bool::from(
                hash(token)
                    .as_bytes()
                    .ct_eq(workspaces::text(&record["digest"]).as_bytes())
            ),
        "invalid ticket"
    );
    ensure!(
        p.db.take("enrollment", id).await?.is_some(),
        "ticket already used"
    );
    let credential = format!(
        "device.{}.{}.{}",
        id,
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    let data = json!({"id":id,"digest":hash(&credential),"created":now()});
    ensure!(
        p.db.insert("workspace", id, &record["workspace"]).await?,
        "workspace exists"
    );
    ensure!(p.db.insert("device", id, &data).await?, "device exists");
    let _ = p.events.send(());
    Ok(json!({"id":id,"credential":credential,"protocol":2}))
}

pub(super) async fn connected(p: &Portal, token: &str) -> Result<String> {
    ensure!(p.team, "not an organization");
    let id = ticket_id(token, "device")?;
    let record = p.db.get("device", id).await?.context("invalid device")?;
    ensure!(
        bool::from(
            hash(token)
                .as_bytes()
                .ct_eq(workspaces::text(&record["digest"]).as_bytes())
        ) && p
            .db
            .get("workspace", id)
            .await?
            .is_some_and(|w| w["reverse"] == true),
        "invalid device"
    );
    Ok(id.to_string())
}

pub(super) async fn revoke(p: &Portal, user: &Actor, id: &str) -> Result<Value> {
    ensure!(
        p.team
            && user.admin
            && user.recent()
            && user.allowed("", "", "", authorization::Action::Tokens),
        "access denied"
    );
    Uuid::parse_str(id)?;
    let _edit = p.edit.lock().await;
    p.audit(user, "enrollment.revoke", id, "pending").await?;
    p.db.remove("enrollment", id).await?;
    p.db.remove("device", id).await?;
    super::connections::disconnect(p, id);
    if p.db
        .get("workspace", id)
        .await?
        .is_some_and(|v| v["reverse"] == true)
    {
        p.db.remove("workspace", id).await?;
    }
    p.audit(user, "enrollment.revoke", id, "succeeded").await?;
    Ok(json!({"ok":true}))
}
