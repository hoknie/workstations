use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{fs, path::Path, sync::LazyLock};
use workspaces::merge;

static VALIDATOR: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema = serde_json::from_str(include_str!("../../../assets/workspace.schema.json"))
        .expect("workspace schema");
    jsonschema::draft7::new(&schema).expect("valid workspace schema")
});

fn read(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).with_context(|| path.display().to_string())?;
    parse(path, &bytes)
}

fn parse(path: &Path, bytes: &[u8]) -> Result<Value> {
    let mut yaml: yaml_serde::Value = yaml_serde::from_slice(bytes).map_err(|e| {
        anyhow::anyhow!(
            "invalid YAML or duplicate key in {} at {:?}",
            path.display(),
            e.location()
        )
    })?;
    yaml.apply_merge().context("invalid YAML merge")?;
    Ok(serde_json::to_value(yaml)?)
}

pub fn load(path: &Path) -> Result<Value> {
    let mut data = read(path)?;
    let local = path.with_extension("local.yaml");
    if local.try_exists()? {
        merge(&mut data, read(&local)?)
    }
    validate(path, data)
}

pub fn example() -> Result<Value> {
    let path = Path::new("config/config.example.yaml");
    validate(
        path,
        parse(path, include_bytes!("../../../config/config.example.yaml"))?,
    )
}

fn validate(path: &Path, data: Value) -> Result<Value> {
    if let Err(e) = VALIDATOR.validate(&data) {
        bail!(
            "{} at {} violates {}",
            path.display(),
            e.instance_path(),
            e.schema_path()
        )
    }
    crate::Server::parse(&data)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_workspaces_resolve_all_profiles() -> Result<()> {
        // Read only the checked-in YAML. A developer's local override must not affect CI.
        let path = Path::new("config/config.yaml");
        let sample = validate(
            path,
            parse(path, include_bytes!("../../../config/config.yaml"))?,
        )?;
        for doc in [sample, example()?] {
            workspaces::validate(&doc)?;
            workspaces::Workspace::resolve(
                &doc,
                workspaces::text(&doc["default_profile"]),
                "development",
            )?;
            for (id, _) in workspaces::fields(&doc["profiles"]) {
                workspaces::Workspace::resolve(&doc, id, "development")?;
            }
        }
        Ok(())
    }
}
