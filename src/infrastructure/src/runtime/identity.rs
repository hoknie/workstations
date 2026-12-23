use anyhow::{Context, Result, ensure};
use workspaces::Diagnostic;

use std::process::Command;

pub(super) fn identity(pid: i32) -> Result<Option<String>> {
    if pid <= 1 {
        return Ok(None);
    }
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "pgid=,lstart="])
        .output()
        .context(Diagnostic::process_inspection_failed())?;
    if !out.status.success() && out.stdout.is_empty() && out.stderr.is_empty() {
        return Ok(None);
    }
    ensure!(out.status.success(), Diagnostic::ps_failed(pid));
    let line = String::from_utf8(out.stdout)?;
    let line = line.trim();
    Ok((line
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<i32>().ok())
        == Some(pid))
    .then(|| line.to_owned()))
}
