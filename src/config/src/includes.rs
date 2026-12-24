use super::{loader::Loader, source::Source};
use anyhow::Result;
use std::path::Path;

pub(super) fn read(path: &Path) -> Result<(serde_json::Value, Source)> {
    let (yaml, source) = Loader::default().file(path)?;
    Ok((serde_json::to_value(yaml)?, source))
}

pub(super) fn parse(path: &Path, bytes: &[u8]) -> Result<(serde_json::Value, Source)> {
    let (yaml, source) = Loader::default().document(path, bytes)?;
    Ok((serde_json::to_value(yaml)?, source))
}
