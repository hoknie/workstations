use super::Supervisor;
use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    process::Command,
    thread,
    time::{Duration, Instant},
};

impl Supervisor {
    pub const MANAGER: &'static str = "launchd";
    fn domain() -> String {
        format!("gui/{}", nix::unistd::Uid::effective())
    }
    fn target(&self) -> String {
        format!("{}/{}", Self::domain(), self.name)
    }
    pub fn inspect(&self) -> Result<Option<Vec<String>>> {
        let result = Command::new("launchctl")
            .args(["print", &self.target()])
            .output()
            .context("cannot query launchd")?;
        if result.status.success() {
            // Never expose the full launchctl dump: it includes arguments and environment.
            let info = String::from_utf8_lossy(&result.stdout);
            let summary = info
                .lines()
                .map(str::trim)
                .filter(|line| {
                    [
                        "pid = ",
                        "runs = ",
                        "last exit code = ",
                        "last terminating signal = ",
                    ]
                    .iter()
                    .any(|key| line.starts_with(key))
                })
                .map(str::to_owned)
                .collect();
            return Ok(Some(summary));
        }
        ensure!(
            result.status.code() == Some(113)
                || String::from_utf8_lossy(&result.stderr).contains("Could not find service"),
            "cannot query launchd: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        );
        Ok(None)
    }
    pub fn unload(&self) -> Result<()> {
        if self.loaded()? {
            Self::run(Command::new("launchctl").args(["bootout", &self.target()]))?;
            // bootout may return while the label is still registered.
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.loaded()? {
                ensure!(Instant::now() < deadline, "launchd job is still unloading");
                thread::sleep(Duration::from_millis(50));
            }
        }
        Ok(())
    }
    pub(super) fn register(&self, cmd: &Command) -> Result<()> {
        // Use a plist argument array. Never turn workspace input into a shell command.
        let args = std::iter::once(cmd.get_program())
            .chain(cmd.get_args())
            .map(|arg| arg.to_str().context("launchd requires UTF-8 arguments"))
            .collect::<Result<Vec<_>>>()?;
        let plist = self.log.with_extension("plist");
        let mut environment =
            serde_json::json!({"PATH":env::var("PATH")?,"HOME":env::var("HOME")?});
        if let Ok(file) = env::var("WS_PORTAL_KEY_FILE") {
            environment["WS_PORTAL_KEY_FILE"] = file.into();
        }
        let job = serde_json::json!({
            "Label":self.name, "ProgramArguments":args,
            "WorkingDirectory":env::current_dir()?,
            "EnvironmentVariables":environment,
            "RunAtLoad":true, "KeepAlive":{"SuccessfulExit":false},
            "ThrottleInterval":5,"AbandonProcessGroup":true,
            "StandardOutPath":"/dev/null","StandardErrorPath":self.log
        });
        crate::portal::private_write(&plist, &serde_json::to_vec(&job)?)?;
        let result = Self::run(
            Command::new("plutil")
                .args(["-convert", "xml1"])
                .arg(&plist),
        )
        .and_then(|()| {
            Self::run(
                Command::new("launchctl")
                    .arg("bootstrap")
                    .arg(Self::domain())
                    .arg(&plist),
            )
        });
        let _ = fs::remove_file(plist);
        result
    }
}
