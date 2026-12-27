use super::super::ide_assets::install_assets;
use anyhow::Result;
use std::path::Path;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(in crate::cli) enum Ide {
    Jetbrains,
    Vscode,
}

impl Ide {
    pub(in crate::cli) fn install(self, path: &Path) -> Result<()> {
        let workspace = path.canonicalize()?;
        install_assets(self, &workspace)?;
        config::use_local_editor_schema(&workspace)?;
        super::super::include_sync::Graph::sync(&workspace)?;
        println!("Configured auto-completion: {}", workspace.display());
        match self {
            Self::Jetbrains => eprintln!(
                "Reopen the trusted project with the Shell Script plugin enabled to start Workstations schema watch. Optional save hook: File Watchers plugin. \
                 Install or enable it in Settings > Plugins.\n\
                 In Settings > Tools > File Watchers, enable 'Workstations include schemas'."
            ),
            Self::Vscode => println!(
                "VS Code: trust the folder and install Workstations YAML Includes and YAML by Red Hat from Workspace Recommendations."
            ),
        }
        Ok(())
    }
}
