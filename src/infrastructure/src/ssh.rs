use anyhow::{Result, ensure};
use std::process::Command;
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
    cmd.args([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=8",
        "-p",
        &port.to_string(),
        host,
    ]);
    Ok(cmd)
}
