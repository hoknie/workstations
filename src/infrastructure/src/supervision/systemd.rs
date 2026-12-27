use super::Supervisor;
use anyhow::{Context, Result, ensure};
use std::{env, process::Command};

impl Supervisor {
    pub const MANAGER: &'static str = "systemd --user";
    fn unit(&self) -> String {
        format!("{}.service", self.name)
    }
    pub fn inspect(&self) -> Result<Option<Vec<String>>> {
        let result = Command::new("systemctl")
            .args([
                "--user",
                "show",
                "--property=LoadState,MainPID,NRestarts,Result,ExecMainCode,ExecMainStatus",
                &self.unit(),
            ])
            .output()
            .context("cannot query systemd --user")?;
        let info = String::from_utf8_lossy(&result.stdout);
        if info.lines().any(|line| line == "LoadState=not-found") {
            return Ok(None);
        }
        ensure!(
            result.status.success(),
            "cannot query systemd --user: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        );
        Ok(Some(info.lines().map(str::to_owned).collect()))
    }
    pub fn unload(&self) -> Result<()> {
        if self.loaded()? {
            Self::run(Command::new("systemctl").args(["--user", "stop", &self.unit()]))?;
        }
        Ok(())
    }
    pub(super) fn register(&self, cmd: &Command) -> Result<()> {
        // A transient unit is scoped to the user manager, not enabled at boot.
        let mut run = Command::new("systemd-run");
        run.args([
            "--user",
            "--collect",
            "--quiet",
            "--unit",
            &self.unit(),
            "--same-dir",
            "--expand-environment=no",
            "--property=Restart=on-failure",
            "--property=RestartSec=5s",
            "--property=KillMode=process",
            "--property=RestartForceExitStatus=SIGHUP SIGTERM SIGPIPE",
            "--property=StandardOutput=null",
            "--setenv=PATH",
            "--setenv=HOME",
        ])
        .arg(format!(
            "--property=StandardError=append:{}",
            self.log.display().to_string().replace('%', "%%")
        ));
        if env::var_os("WS_PORTAL_KEY_FILE").is_some() {
            run.arg("--setenv=WS_PORTAL_KEY_FILE");
        }
        Self::run(run.arg("--").arg(cmd.get_program()).args(cmd.get_args()))
    }
}
