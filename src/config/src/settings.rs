use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};
use workspaces::merge;

pub(super) static SCHEMA: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/workspace.schema.json"))
        .expect("workspace schema")
});
static VALIDATOR: LazyLock<jsonschema::Validator> =
    LazyLock::new(|| jsonschema::draft7::new(&SCHEMA).expect("valid workspace schema"));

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

pub fn load(path: &Path) -> Result<Value> {
    let (mut data, mut source) = crate::includes::read(path)?;
    let local = path.with_extension("local.yaml");
    if local.try_exists()? {
        let (patch, locations) = crate::includes::read(&local)?;
        merge(&mut data, patch);
        source.overlay(locations);
    }
    validate(data, source)
}

pub fn example() -> Result<Value> {
    let path = Path::new("config/config.example.yaml");
    {
        let (data, source) =
            crate::includes::parse(path, include_bytes!("../../../config/config.example.yaml"))?;
        validate(data, source)
    }
}

pub(super) fn validate(data: Value, source: crate::source::Source) -> Result<Value> {
    let errors = crate::schema_errors::describe(VALIDATOR.iter_errors(&data), &source);
    if !errors.is_empty() {
        bail!("{}", errors.join("\n  "))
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
        let sample = {
            let (data, source) =
                crate::includes::parse(path, include_bytes!("../../../config/config.yaml"))?;
            validate(data, source)
        }?;
        let starter = Path::new(LOCAL);
        let starter = {
            let (data, source) = crate::includes::parse(starter, STARTER)?;
            validate(data, source)
        }?;
        for doc in [sample, example()?, starter] {
            workspaces::validate(&doc)?;
            workspaces::Workspace::resolve(
                &doc,
                workspaces::text(&doc["default_profile"]),
                workspaces::RunMode::Development,
            )?;
            for (id, _) in workspaces::fields(&doc["profiles"]) {
                workspaces::Workspace::resolve(&doc, id, workspaces::RunMode::Development)?;
            }
        }
        Ok(())
    }
}
