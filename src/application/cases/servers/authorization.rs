use anyhow::Result;
use infrastructure::{
    providers::application_state::ApplicationState,
    storage::server::{Grants, ServerSettings},
};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub(super) fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

pub(super) fn digest(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

pub(super) fn external_key() -> Option<[u8; 32]> {
    std::env::var("WS_PEER_KEY")
        .ok()
        .filter(|value| !value.is_empty())
        .map(|value| digest(&value))
}

pub(super) fn enabled(
    station: &ApplicationState,
    settings: &ServerSettings,
    external: bool,
) -> bool {
    settings
        .enabled
        .or_else(|| station.config["server"]["enabled"].as_bool())
        .unwrap_or(external)
}

pub fn is_enabled(station: &ApplicationState) -> Result<bool> {
    let settings = ServerSettings::load(&ServerSettings::path(&station.paths.state)?)?;
    Ok(enabled(station, &settings, external_key().is_some()))
}

pub(super) fn policy(station: &ApplicationState, name: &str) -> Result<Option<Grants>> {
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
    let settings = ServerSettings::load(&ServerSettings::path(&station.paths.state)?)?;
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

pub(super) fn issue() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
