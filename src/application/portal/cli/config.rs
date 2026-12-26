use anyhow::{Context, Result, ensure};
use infrastructure::portal::{private_dir, private_write};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
pub(super) fn paths(custom: Option<PathBuf>, team: bool) -> Result<(PathBuf, PathBuf)> {
    let home = PathBuf::from(std::env::var_os("HOME").context("set HOME")?);
    ensure!(home.is_absolute(), "HOME must be absolute");
    let cfg = custom.unwrap_or_else(|| {
        home.join(if team {
            ".config/workstation/portal-server.yaml"
        } else {
            ".config/workstation/portal.yaml"
        })
    });
    let cfg = std::path::absolute(cfg)?;
    let mut dir = home.join(".local/share/workstation/portal");
    if team {
        dir.push("organization")
    }
    private_dir(&dir)?;
    Ok((dir, cfg))
}
pub(super) fn init(path: &Path) -> Result<()> {
    let dir = path.parent().context("missing parent")?;

    fs::create_dir_all(dir)?;
    let mut file = fs::File::create_new(path)?;
    use std::io::Write;
    file.write_all(include_bytes!("../../../../assets/portal.yaml"))?;
    setup(path, super::ConfigAction::Sync)
}
pub(super) fn setup(path: &Path, action: super::ConfigAction) -> Result<()> {
    let dir = path.parent().context("missing parent")?;
    ensure!(path.is_file(), "portal configuration not found");
    let cfg = ::config::load_portal(path)?;
    match action {
        super::ConfigAction::Render => println!("{}", yaml_serde::to_string(&cfg)?),
        super::ConfigAction::Check => println!("OK Valid  -  {}", path.display()),
        super::ConfigAction::Sync => {
            let folder = dir.join(".schemas");
            fs::create_dir_all(&folder)?;
            private_write(
                &folder.join("portal.schema.json"),
                include_bytes!("../../../../assets/portal.schema.json"),
            )?;
            let source = fs::read_to_string(path)?;
            let source = if source.starts_with("# yaml-language-server:") {
                source.split_once('\n').map_or("", |(_, rest)| rest)
            } else {
                &source
            };
            let directive = "# yaml-language-server: $schema=.schemas/portal.schema.json";
            private_write(path, format!("{directive}\n{source}").as_bytes())?;
            println!("Portal schema updated: {}", path.display());
        }
    }
    Ok(())
}
pub(super) fn output(data: Value, json: bool) -> Result<()> {
    if json {
        println!("{data}")
    } else {
        print!("{}", yaml_serde::to_string(&data)?)
    }
    Ok(())
}
