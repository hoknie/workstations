use crate::cli::mode::Mode;
pub struct Startup<'a> {
    pub port_override: Option<u16>,
    pub mode: Mode,
    pub no_key: bool,
    pub restart: bool,
    pub explicit_profile: Option<&'a str>,
}

use infrastructure::providers::application_state::{ApplicationState, EXAMPLE};
use std::{path::Path, process::Command};
impl Startup<'_> {
    pub(super) fn foreground_command(
        &self,
        path: &Path,
        station: &ApplicationState,
        port: u16,
    ) -> anyhow::Result<Command> {
        // Spawn a plain foreground server. Replaying "restart" would stop it twice.
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["ui", "process", "start", "--foreground", "--port"])
            .arg(port.to_string());
        if path == Path::new(EXAMPLE) {
            cmd.arg("--example");
        } else {
            cmd.arg("--config").arg(path);
        }
        cmd.arg("--mode").arg(station.mode.as_ref());
        if self.no_key {
            cmd.arg("--no-key");
        }
        if let Some(profile) = self.explicit_profile {
            cmd.arg("--profile").arg(profile);
        }
        for (key, value) in &station.vars {
            cmd.arg("--set").arg(format!("{key}={value}"));
        }
        Ok(cmd)
    }
}
