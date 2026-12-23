use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use uuid::Uuid;
use workspaces::Diagnostic;

use super::{AccessToken, control_directory};

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServerSettings {
    pub enabled: Option<bool>,
    pub digest: Option<[u8; 32]>,
    pub expires_at: Option<u64>,
    #[serde(default)]
    pub tokens: BTreeMap<String, AccessToken>,
}

impl ServerSettings {
    pub fn path(state: &Path) -> Result<PathBuf> {
        Ok(control_directory()?
            .join(
                state
                    .file_name()
                    .context(Diagnostic::invalid_workspace_state())?,
            )
            .with_extension("server.json"))
    }

    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).context(Diagnostic::invalid_server_settings())
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension(Uuid::new_v4().simple().to_string());
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec(self)?)?;
            file.sync_all()?;
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
