use anyhow::{Result, ensure};
use infrastructure::providers::application_state::ApplicationState;
use std::path::Path;

pub(super) fn initialize(station: &ApplicationState, path: &Path, schema: bool) -> Result<()> {
    ensure!(!station.preview, "preview is read-only");
    if schema {
        let _lock = station.lock()?;
        let status = if config::update_editor_schema(path)? {
            "Updated schema"
        } else {
            "Schema already current"
        };
        println!("{status}: {}", path.display());
        return Ok(());
    }
    if station.config["env"]["template"].is_null() {
        println!("Workspace already exists: {}", path.display());
        return Ok(());
    }
    let _lock = station.lock()?;
    let path =
        infrastructure::environment::initialize(&station.paths.root, &station.config["env"])?;
    println!("OK {}", path.display());
    Ok(())
}
