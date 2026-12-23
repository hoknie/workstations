use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use uuid::Uuid;
use workspaces::Diagnostic;

pub fn control_directory() -> Result<PathBuf> {
    let dir =
        PathBuf::from(std::env::var_os("HOME").context(Diagnostic::missing_home())?).join(".ws-ui");
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&dir)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err(e.into());
    }
    let meta = fs::symlink_metadata(&dir)?;
    ensure!(
        meta.is_dir() && meta.mode() & 0o077 == 0 && meta.uid() == unsafe { nix::libc::geteuid() },
        Diagnostic::private_directory(dir.to_string_lossy())
    );
    Ok(dir)
}

pub type Grants = BTreeMap<String, BTreeSet<String>>;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AccessToken {
    pub digest: [u8; 32],
    // None follows a named YAML policy. Removing it disables the key.
    pub grants: Option<Grants>,
    pub expires_at: Option<u64>,
}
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
