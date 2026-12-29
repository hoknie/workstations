use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::PathBuf,
};
use workspaces::Diagnostic;

pub fn control_directory() -> Result<PathBuf> {
    let dir =
        PathBuf::from(std::env::var_os("HOME").context(Diagnostic::missing_home())?).join(".ws-ui");
    private_directory(dir)
}

pub(crate) fn private_directory(dir: PathBuf) -> Result<PathBuf> {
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
