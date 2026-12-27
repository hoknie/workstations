use anyhow::{Context, Result, bail, ensure};
use infrastructure::supervision::Supervisor;
use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
use tokio::time::sleep;

/// Keep supervisor policy separate from each server's private socket protocol.
pub(crate) struct Background {
    service: Supervisor,
    explicit: bool,
}

impl Background {
    pub fn new(socket: &Path, explicit: bool) -> Self {
        Self {
            service: Supervisor::new(socket),
            explicit,
        }
    }
    pub fn configure(&self, setting: super::daemon::Daemon) -> Result<()> {
        use super::daemon::Daemon;
        let _lock = self.service.lock()?;
        match setting {
            Daemon::Enable => self.service.enable(),
            Daemon::Disable => self.service.disable(),
            Daemon::Process(_) => unreachable!(),
        }
    }
    fn warn() {
        eprintln!(
            "Warning: no daemon configured. The server will not restart after a crash. Use 'daemon enable' to enable recovery."
        );
    }
    pub fn status(&self, running: bool, json: bool) -> Result<()> {
        let configured = self.service.configured()?;
        if !configured && !self.explicit {
            Self::warn();
        }
        let details = if configured {
            self.service.inspect()?
        } else {
            None
        };
        let loaded = details.is_some();
        if self.explicit {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "manager":Supervisor::MANAGER,
                        "configured":configured,
                        "loaded":loaded,
                        "running":running && loaded,
                        "log":self.service.log,
                        "diagnostics":details.unwrap_or_default()
                    })
                );
            } else {
                println!(
                    "Manager: {}\nConfigured: {configured}\nLoaded: {loaded}\nRunning: {}\nLog: {}",
                    Supervisor::MANAGER,
                    running && loaded,
                    self.service.log.display()
                );
                for line in details.unwrap_or_default() {
                    println!("{line}");
                }
            }
        } else if configured && running && !loaded {
            eprintln!(
                "Warning: the running server is outside supervision. Use 'daemon restart' to replace it."
            );
        }
        Ok(())
    }
    pub async fn stop(&self, shutdown: impl AsyncFn() -> Result<bool>) -> Result<bool> {
        let _lock = self.service.lock()?;
        let configured = self.service.configured()?;
        if self.explicit && !configured {
            return Ok(false);
        }
        if !configured {
            Self::warn();
        }
        let loaded = configured && self.service.loaded()?;
        let stopped = if !self.explicit || loaded {
            shutdown().await?
        } else {
            false
        };
        if loaded {
            self.service.unload()?;
        }
        if stopped || loaded {
            self.service.record("Stopped by request")?;
        }
        Ok(stopped || loaded)
    }
    pub async fn start(
        &self,
        cmd: Command,
        restart: bool,
        query: impl AsyncFn() -> Result<Option<String>>,
        shutdown: impl AsyncFn() -> Result<bool>,
    ) -> Result<String> {
        let _lock = self.service.lock()?;
        let managed = self.service.configured()?;
        ensure!(
            !self.explicit || managed,
            "daemon disabled; run 'daemon enable' first"
        );
        if !managed {
            Self::warn();
        }
        if managed {
            ensure!(
                std::env::var_os("WS_PORTAL_KEY").is_none_or(|v| v.is_empty())
                    && std::env::var_os("WS_PEER_KEY").is_none_or(|v| v.is_empty()),
                "daemon cannot inherit inline keys; use WS_PORTAL_KEY_FILE or a stored peer key"
            );
        }
        let loaded = managed && self.service.loaded()?;
        if restart {
            shutdown().await?;
            if loaded {
                self.service.unload()?;
            }
        } else if let Some(link) = query().await? {
            ensure!(
                !managed || loaded,
                "server already running without supervision; use 'daemon restart' to replace it"
            );
            return Ok(link);
        }
        let launched = restart || !loaded;
        let mut child = if launched {
            self.service.launch(cmd, managed)?
        } else {
            None
        };
        let result = async {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(link) = query().await? {
                    return Ok(link);
                }
                if let Some(child) = child.as_mut()
                    && let Some(status) = child.try_wait()?
                {
                    bail!("server exited ({status})");
                }
                ensure!(
                    Instant::now() < deadline,
                    "server did not become ready within 10 seconds"
                );
                sleep(Duration::from_millis(50)).await;
            }
        }
        .await;
        if result.is_err() && launched {
            if let Some(mut child) = child {
                let _ = child.kill();
                let _ = child.wait();
            } else {
                self.service.unload()?;
            }
        }
        result.with_context(|| format!("server startup failed; see {}", self.service.log.display()))
    }
}
