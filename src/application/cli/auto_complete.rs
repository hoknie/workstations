use super::ide_assets::install_assets;
use anyhow::Result;
use std::path::Path;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Ide {
    Jetbrains,
    Vscode,
}

impl Ide {
    pub(super) fn install(self, path: &Path) -> Result<()> {
        let workspace = path.canonicalize()?;
        install_assets(self, &workspace)?;
        config::use_local_editor_schema(&workspace)?;
        super::include_sync::Graph::sync(&workspace)?;
        println!("Configured auto-completion: {}", workspace.display());
        if matches!(self, Self::Vscode) {
            println!(
                "VS Code: trust the folder and install Workstations YAML Includes and YAML by Red Hat from Workspace Recommendations."
            );
        }
        Ok(())
    }
}
