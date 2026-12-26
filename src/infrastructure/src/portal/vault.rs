use super::cipher::Cipher;
use anyhow::{Result, ensure};
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};
pub fn private_dir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    let info = fs::symlink_metadata(path)?;
    ensure!(
        info.is_dir() && info.permissions().mode() & 0o077 == 0,
        "portal state directory must be private (0700): {}",
        path.display()
    );
    Ok(())
}
pub fn private_write(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_file_name(uuid::Uuid::new_v4().to_string());
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    fs::rename(tmp, path)?;
    Ok(())
}
pub(super) fn key(home: &Path) -> Result<Cipher> {
    private_dir(home)?;
    if let Some(path) = std::env::var_os("WS_PORTAL_KEY_FILE") {
        return Cipher::new(&fs::read_to_string(path)?);
    }
    if let Ok(value) = std::env::var("WS_PORTAL_KEY") {
        return Cipher::new(&value);
    }
    let path = home.join("master.key");
    if !path.try_exists()? {
        ensure!(
            !home.join("portal.db").try_exists()?,
            "existing database requires its original master key"
        );
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(Cipher::generate()?.as_bytes())?;
        file.sync_all()?;
    }
    let info = fs::symlink_metadata(&path)?;
    ensure!(
        info.is_file() && info.permissions().mode() & 0o077 == 0,
        "portal master key must be private (0600)"
    );
    Cipher::new(&fs::read_to_string(path)?)
}
