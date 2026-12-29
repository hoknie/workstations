use crate::storage::server::{control_directory, private_directory};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use workspaces::Diagnostic;

pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

pub fn ssh(host: &str, port: u64) -> Result<Command> {
    ensure!(
        !host.is_empty()
            && !host.starts_with('-')
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".@:_-".contains(&b)),
        Diagnostic::invalid_ssh_host()
    );
    let mut cmd = Command::new("ssh");
    cmd.args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8"]);
    // Never retry the remote command: it may already have changed the service.
    // Let OpenSSH handle missing or stale masters before opening a session.
    if let Ok(root) = control_directory()
        && let Some(path) = socket_path(&root, host)
    {
        cmd.args(["-o", "ControlMaster=auto", "-o", "ControlPersist=60s", "-S"])
            .arg(path);
    }
    cmd.arg("-p").arg(port.to_string()).arg(host);
    Ok(cmd)
}

// %C separates the resolved host, user, port and jump host. Also isolate
// aliases with distinct SSH policies that resolve to the same destination.
fn socket_path(root: &Path, host: &str) -> Option<PathBuf> {
    let hash = digest(&SHA256, host.as_bytes());
    let alias = URL_SAFE_NO_PAD.encode(&hash.as_ref()[..8]);
    let mut dir = root.join("ssh");
    // macOS sun_path is 104 bytes. OpenSSH appends a temporary suffix
    // (dot plus 16 characters) while creating its socket.
    if !dir.is_absolute()
        || dir.as_os_str().len() + 1 + alias.len() + 1 + 40 + 17 >= 104
        || dir.to_str().is_none_or(|s| s.contains(['%', '$']))
    {
        dir = PathBuf::from(format!("/tmp/ws-ssh-{}", nix::unistd::Uid::effective()));
    }
    let dir = private_directory(dir).ok()?;
    Some(dir.join(format!("{alias}-%C")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, symlink};
    #[test]
    fn socket_is_private_stable_and_alias_specific() {
        let root = PathBuf::from(format!(
            "/tmp/ws-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        ));
        std::fs::create_dir(&root).unwrap();
        let first = socket_path(&root, "deploy@alpha").unwrap();
        assert_eq!(first.parent().unwrap(), root.join("ssh"));
        assert_eq!(first, socket_path(&root, "deploy@alpha").unwrap());
        assert_ne!(first, socket_path(&root, "deploy@beta").unwrap());
        assert!(first.to_str().unwrap().ends_with("-%C"));
        assert_eq!(
            std::fs::metadata(root.join("ssh")).unwrap().mode() & 0o777,
            0o700
        );
        std::fs::remove_dir(root.join("ssh")).unwrap();
        symlink(&root, root.join("ssh")).unwrap();
        assert!(socket_path(&root, "deploy@alpha").is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
