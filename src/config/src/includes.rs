use super::loader::Loader;
use anyhow::Result;
use std::path::Path;

pub(super) fn read(path: &Path) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(Loader::default().file(path)?)?)
}

pub(super) fn parse(path: &Path, bytes: &[u8]) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(
        Loader::default().document(path, bytes)?,
    )?)
}
