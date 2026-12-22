use anyhow::{Result, bail, ensure};
use infrastructure::{
    providers::application_state::ApplicationState, storage::server::ServerSettings,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;
use workspaces::Diagnostic;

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

pub fn authorize(station: &ApplicationState, token: &str) -> Result<bool> {
    if station.preview || token.is_empty() {
        return Ok(false);
    }
    let settings = ServerSettings::load(&ServerSettings::path(&station.state)?)?;
    let external = external_key();
    Ok(enabled(station, &settings, external.is_some())
        && external
            .or(settings.digest)
            .is_some_and(|expected| bool::from(expected.ct_eq(&digest(token)))))
}

pub fn admin(station: &ApplicationState, task: &str) -> Result<Value> {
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
    match task {
        "status" => (),
        "enable" => settings.enabled = Some(true),
        "disable" => settings.enabled = Some(false),
        "reset" => settings.enabled = None,
        "generate" | "revoke" if external => bail!(Diagnostic::external_key()),
        "generate" => {
            let key = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
            settings.digest = Some(digest(&key));
            token = Some(key);
        }
        "revoke" => settings.digest = None,
        _ => bail!(Diagnostic::unknown_server_action()),
    }
    if task != "status" {
        settings.save(&path)?;
    }
    let mut result = json!({
        "enabled": enabled(station, &settings, external),
        "external": external,
        "has_token": external || settings.digest.is_some(),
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
