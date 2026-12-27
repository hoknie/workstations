use anyhow::{Context, Result};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};
use workspaces::Diagnostic;
use workspaces::{storage::selection::SelectionStore, transfers::selection::Selection};

#[derive(Clone)]
pub enum LocalSelection {
    Preview(Selection),
    File(PathBuf),
}

impl SelectionStore for LocalSelection {
    fn load(&self) -> Result<Selection> {
        match self {
            Self::Preview(value) => Ok(value.clone()),
            Self::File(path) if path.try_exists()? => {
                Ok(serde_json::from_slice(&fs::read(path)?)
                    .context(Diagnostic::invalid_selection())?)
            }
            _ => Ok(Selection::default()),
        }
    }

    fn save(&mut self, selection: Selection) -> Result<()> {
        match self {
            Self::Preview(value) => *value = selection,
            Self::File(path) => {
                let tmp = path.with_extension("tmp");
                let mut file = fs::OpenOptions::new()
                    .create(true)
                    .truncate(true)
                    .write(true)
                    .mode(0o600)
                    .open(&tmp)?;
                file.write_all(&serde_json::to_vec(&selection)?)?;
                file.sync_all()?;
                fs::rename(tmp, path)?;
            }
        }
        Ok(())
    }
}
