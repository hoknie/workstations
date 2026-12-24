use anyhow::Result;
use std::path::Path;

use super::jetbrains;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Ide {
    Jetbrains,
}

impl Ide {
    pub(super) fn install(self, path: &Path) -> Result<()> {
        let workspace = path.canonicalize()?;
        match self {
            Self::Jetbrains => jetbrains::install(&workspace)?,
        }
        config::use_local_editor_schema(&workspace)?;
        println!("Configured auto-completion: {}", workspace.display());
        Ok(())
    }
}
