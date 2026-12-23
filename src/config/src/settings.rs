use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};
use workspaces::merge;

static VALIDATOR: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema = serde_json::from_str(include_str!("../../../assets/workspace.schema.json"))
        .expect("workspace schema");
    jsonschema::draft7::new(&schema).expect("valid workspace schema")
});

// A broken symlink is a configuration error, not permission to use another workspace.
fn present(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| path.display().to_string()),
    }
}

const LOCAL: &str = "workspace.yaml";
const STARTER: &[u8] = include_bytes!("../../../assets/workspace.yaml");

fn home_workspace() -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .context(
            "Cannot locate the home workspace. Set HOME to an absolute path or use -c PATH.",
        )?;
    Ok(home.join(".config/workstation/workspace.yaml"))
}

// Initialization targets one location. Never fall back to a different workspace.
pub fn init_workspace(global: bool, schema: bool) -> Result<(PathBuf, bool)> {
    let path = if global {
        let path = home_workspace()?;
        fs::create_dir_all(path.parent().unwrap()).with_context(|| path.display().to_string())?;
        path
    } else {
        PathBuf::from(LOCAL)
    };
    match fs::File::create_new(&path) {
        Ok(mut file) => {
            if schema {
                writeln!(file, "{}", crate::editor_schema::directive())
                    .with_context(|| path.display().to_string())?;
            }
            file.write_all(STARTER)
                .with_context(|| path.display().to_string())?;
            Ok((path, true))
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok((path, false)),
        Err(error) => Err(error).with_context(|| path.display().to_string()),
    }
}

pub fn discover() -> Result<PathBuf> {
    let local = PathBuf::from(LOCAL);
    if present(&local)? {
        return Ok(local);
    }
    let default = home_workspace()?;
    if present(&default)? {
        return Ok(default);
    }
    bail!(
        "No workspace configuration found. Checked ./workspace.yaml and {}. Run ws init or ws init --global, or use -c PATH or --example.",
        default.display()
    )
}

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
        let starter = Path::new(LOCAL);
        let starter = validate(starter, parse(starter, STARTER)?)?;
        for doc in [sample, example()?, starter] {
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
