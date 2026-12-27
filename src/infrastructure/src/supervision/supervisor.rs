use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::SystemTime,
};

/// One registration per private control socket, including separate Personal and Team homes.
pub struct Supervisor {
    pub(super) name: String,
    marker: PathBuf,
    pub log: PathBuf,
}

impl Supervisor {
    pub fn new(socket: &Path) -> Self {
        let digest =
            ring::digest::digest(&ring::digest::SHA256, socket.as_os_str().as_encoded_bytes());
        let id = u64::from_be_bytes(digest.as_ref()[..8].try_into().unwrap());
        Self {
            name: format!("dev.workstation.ws-{id:016x}"),
            marker: socket.with_extension("daemon"),
            log: socket.with_extension("server.log"),
        }
    }
    pub fn loaded(&self) -> Result<bool> {
        Ok(self.inspect()?.is_some())
    }
    pub fn configured(&self) -> Result<bool> {
        Ok(self.marker.try_exists()?)
    }
    pub fn lock(&self) -> Result<fs::File> {
        let lock = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .open(self.marker.with_extension("lifecycle.lock"))?;
        lock.try_lock()
            .context("another server management command is in progress")?;
        Ok(lock)
    }
    pub fn enable(&self) -> Result<()> {
        if !self.configured()? {
            self.inspect()?;
            crate::portal::private_write(&self.marker, self.name.as_bytes())?;
        }
        Ok(())
    }
    pub fn disable(&self) -> Result<()> {
        if self.configured()? {
            ensure!(
                !self.loaded()?,
                "daemon still loaded; run 'daemon stop' first"
            );
            fs::remove_file(&self.marker)?;
        }
        Ok(())
    }
    pub fn record(&self, event: &str) -> Result<fs::File> {
        let mut log = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .open(&self.log)?;
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_secs();
        writeln!(log, "{timestamp} {event}")?;
        Ok(log)
    }
    pub fn launch(&self, mut cmd: Command, managed: bool) -> Result<Option<Child>> {
        if managed {
            self.record("Starting supervised server")?;
            self.register(&cmd)?;
            return Ok(None);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(self.record("Starting unsupervised server")?);
        // SAFETY: setsid is async-signal-safe and only affects the child.
        unsafe {
            cmd.pre_exec(|| nix::unistd::setsid().map(|_| ()).map_err(Into::into));
        }
        Ok(Some(cmd.spawn()?))
    }

    pub(super) fn run(cmd: &mut Command) -> Result<()> {
        let tool = cmd.get_program().to_string_lossy().into_owned();
        let result = cmd.output().with_context(|| format!("cannot run {tool}"))?;
        ensure!(
            result.status.success(),
            "{tool} failed ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        );
        Ok(())
    }
}
