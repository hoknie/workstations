use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path, sync::LazyLock};

pub fn validate_portal(data: &Value) -> Result<()> {
    static SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
        jsonschema::draft7::new(
            &serde_json::from_str(include_str!("../../../assets/portal.schema.json")).unwrap(),
        )
        .unwrap()
    });
    if let Err(error) = SCHEMA.validate(data) {
        anyhow::bail!("invalid portal configuration at {}", error.instance_path())
    }
    ensure!(
        data["tls"].is_null() || data["trusted_proxy"].is_null(),
        "choose TLS or a trusted proxy"
    );
    for group in ["users", "groups", "roles"] {
        let mut seen = HashSet::new();
        for v in data[group].as_array().into_iter().flatten() {
            ensure!(
                v["id"]
                    .as_str()
                    .is_some_and(|id| !id.trim().is_empty() && seen.insert(id)),
                "duplicate or empty id in {group}"
            );
        }
    }
    let mut ids = HashSet::new();
    for entry in data["workspaces"].as_array().into_iter().flatten() {
        ensure!(ids.insert(entry["id"].as_str()), "duplicate workspace ID")
    }
    Ok(())
}
pub fn load_portal(path: &Path) -> Result<Value> {
    let mut doc = if path.try_exists()? {
        crate::includes::read(path)?.0
    } else {
        json!({"version":1})
    };
    let overlay = path.with_extension("local.yaml");
    if overlay.try_exists()? {
        workspaces::merge(&mut doc, crate::includes::read(&overlay)?.0)
    }
    validate_portal(&doc)?;
    Ok(doc)
}
pub fn validate_workspace_text(path: &Path, bytes: &[u8]) -> Result<Value> {
    let (mut doc, mut source) = crate::includes::parse(path, bytes)?;
    let local = path.with_extension("local.yaml");
    if local.try_exists()? {
        let (patch, locations) = crate::includes::read(&local)?;
        workspaces::merge(&mut doc, patch);
        source.overlay(locations)
    }
    crate::settings::validate((doc, source))
}
