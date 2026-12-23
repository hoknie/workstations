use anyhow::{Result, bail, ensure};
use infrastructure::{
    providers::application_state::ApplicationState,
    storage::server::{AccessToken, Grants, ServerSettings},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;
use workspaces::{Diagnostic, storage::selection::SelectionStore};

fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

fn digest(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

fn external_key() -> Option<[u8; 32]> {
    std::env::var("WS_PEER_KEY")
        .ok()
        .filter(|value| !value.is_empty())
        .map(|value| digest(&value))
}

fn enabled(station: &ApplicationState, settings: &ServerSettings, external: bool) -> bool {
    settings
        .enabled
        .or_else(|| station.config["server"]["enabled"].as_bool())
        .unwrap_or(external)
}

pub fn is_enabled(station: &ApplicationState) -> Result<bool> {
    let settings = ServerSettings::load(&ServerSettings::path(&station.state)?)?;
    Ok(enabled(station, &settings, external_key().is_some()))
}

fn policy(station: &ApplicationState, name: &str) -> Result<Option<Grants>> {
    station.config["server"]["tokens"]
        .get(name)
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(Into::into)
}
pub fn authorize(station: &ApplicationState, token: &str) -> Result<Option<Grants>> {
    if station.preview || token.is_empty() {
        return Ok(None);
    }
    let settings = ServerSettings::load(&ServerSettings::path(&station.state)?)?;
    let external = external_key();
    if !enabled(station, &settings, external.is_some()) {
        return Ok(None);
    }
    let supplied = digest(token);
    let time = now()?;
    if external
        .or(settings
            .digest
            .filter(|_| settings.expires_at.is_none_or(|end| end > time)))
        .is_some_and(|expected| bool::from(expected.ct_eq(&supplied)))
    {
        return Ok(Some(Grants::new()));
    }
    for (name, entry) in settings.tokens {
        if bool::from(entry.digest.ct_eq(&supplied))
            && entry.expires_at.is_none_or(|end| end > time)
        {
            return match entry.grants {
                Some(g) => Ok(Some(g)),
                None => policy(station, &name),
            };
        }
    }
    Ok(None)
}

fn issue() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn admin(
    station: &ApplicationState,
    task: &str,
    name: Option<&str>,
    grants: Option<Grants>,
    ttl_seconds: Option<u64>,
) -> Result<Value> {
    ensure!(!station.preview, Diagnostic::admin_preview());
    let _lock = if task == "status" {
        None
    } else {
        station.lock()?
    };
    let path = ServerSettings::path(&station.state)?;
    let mut settings = ServerSettings::load(&path)?;
    let external = external_key().is_some();
    let mut token = None;
    let time = now()?;
    if let Some(ttl) = ttl_seconds {
        ensure!(
            task == "generate" && (1..=31_536_000).contains(&ttl),
            Diagnostic::invalid_admin_request()
        );
    }
    let expires_at = ttl_seconds.map(|ttl| time + ttl);
    let ws = workspaces::Workspace::selected(
        &station.config,
        &station.profile,
        &station.mode,
        &station.store.load()?,
    )?;
    let resources = ws
        .resources
        .values()
        .filter(|r| !r.remote && r.method != "command")
        .map(|r| {
            let ops = ["logs", "start", "stop", "restart"]
                .into_iter()
                .filter(|op| r.permits(op))
                .collect::<Vec<_>>();
            (r.name.clone(), ops)
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    if let Some(name) = name {
        ensure!(
            (1..=64).contains(&name.len())
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
            Diagnostic::invalid_admin_request()
        );
        let yaml = policy(station, name)?;
        if let Some(g) = &grants {
            ensure!(
                yaml.is_none()
                    && g.iter().all(|(id, ops)| !ops.is_empty()
                        && resources.get(id).is_some_and(|allowed| ops
                            .iter()
                            .all(|op| allowed.contains(&op.as_str())))),
                Diagnostic::invalid_admin_request()
            );
        }
        match task {
            "generate" => {
                ensure!(
                    yaml.is_some() || grants.is_some(),
                    Diagnostic::invalid_admin_request()
                );
                let key = issue();
                settings.tokens.insert(
                    name.into(),
                    AccessToken {
                        digest: digest(&key),
                        expires_at,
                        grants,
                    },
                );
                token = Some(key);
            }
            "update" if grants.is_some() => {
                let entry = settings
                    .tokens
                    .get_mut(name)
                    .ok_or_else(|| anyhow::anyhow!(Diagnostic::invalid_admin_request()))?;
                ensure!(entry.grants.is_some(), Diagnostic::invalid_admin_request());
                entry.grants = grants;
            }
            "revoke" if grants.is_none() => {
                ensure!(
                    settings.tokens.remove(name).is_some(),
                    Diagnostic::invalid_admin_request()
                );
            }
            _ => bail!(Diagnostic::invalid_admin_request()),
        }
    } else {
        ensure!(grants.is_none(), Diagnostic::invalid_admin_request());
        match task {
            "status" => (),
            "enable" => settings.enabled = Some(true),
            "disable" => settings.enabled = Some(false),
            "reset" => settings.enabled = None,
            "generate" | "revoke" if external => bail!(Diagnostic::external_key()),
            "generate" => {
                let key = issue();
                settings.digest = Some(digest(&key));
                settings.expires_at = expires_at;
                token = Some(key);
            }
            "revoke" => {
                settings.digest = None;
                settings.expires_at = None;
            }
            _ => bail!(Diagnostic::unknown_server_action()),
        }
    }
    if task != "status" {
        settings.save(&path)?;
    }
    let mut tokens = serde_json::Map::new();
    for (id, group) in workspaces::fields(&station.config["server"]["tokens"]) {
        tokens.insert(
            id.clone(),
            json!({"yaml":true,"active":false,"grants":group}),
        );
    }
    for (id, entry) in &settings.tokens {
        let group = entry.grants.clone().or(policy(station, id)?);
        let expired = entry.expires_at.is_some_and(|end| time >= end);
        tokens.insert(id.clone(),json!({
            "yaml":entry.grants.is_none(), "active":group.is_some() && !expired,
            "issued":true, "rotatable":group.is_some(), "expires_at":entry.expires_at, "expired":expired,
            "grants":group.unwrap_or_default()
        }));
    }
    let mut result = json!({
    "tokens":tokens,"resources":resources,
        "enabled": enabled(station, &settings, external),
        "external": external,
        "has_token": external || settings.digest.is_some(),
        "expires_at": if external {None} else {settings.expires_at},
        "expired": !external && settings.expires_at.is_some_and(|end| time >= end),
        "server_time": time,
        "overridden": settings.enabled.is_some(),
    });
    if let Some(server) = config::Server::parse(&station.config)? {
        result["url"] = json!(server.url());
        result["host"] = json!(server.host);
        result["port"] = json!(server.port);
    }
    if let Some(token) = token {
        result["token"] = Value::String(token);
    }
    Ok(result)
}
