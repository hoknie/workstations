use crate::progress;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use workspaces::ControlMethod;
use workspaces::Stage;
use workspaces::{Dependency, Diagnostic};
use workspaces::{Health, Readiness, ResourceState};

use std::{
    net::{TcpStream, ToSocketAddrs},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use workspaces::{items, text};

use super::{Runtime, time::duration};

impl Runtime<'_> {
    pub(super) fn probe(&self, h: &Value) -> Result<bool> {
        let timeout = duration(&h["timeout"], 3);
        if let Some(url) = h["http"]["url"].as_str() {
            let out = progress::output(
                Command::new("curl").args([
                    "-q",
                    "-s",
                    "--max-time",
                    &timeout.as_secs_f64().to_string(),
                    "-o",
                    "/dev/null",
                    "-w",
                    "%{http_code}",
                    "--",
                    &self.expand(url)?,
                ]),
                None,
                |_| {},
            )?;
            let code = String::from_utf8(out.stdout)?.parse::<u64>()?;
            let statuses = &h["http"]["statuses"];
            Ok(out.status.success()
                && if statuses.is_null() {
                    (200..300).contains(&code)
                } else {
                    items(statuses).any(|c| *c == code)
                })
        } else {
            let host = self.expand(text(&h["tcp"]["host"]))?;
            let port = h["tcp"]["port"]
                .as_u64()
                .context(Diagnostic::missing_tcp_port())? as u16;
            for address in (host.as_str(), port).to_socket_addrs()? {
                let started = Instant::now();
                while started.elapsed() < timeout {
                    progress::check()?;
                    let remaining = timeout.saturating_sub(started.elapsed());
                    let slice = if progress::active() {
                        remaining.min(Duration::from_millis(200))
                    } else {
                        remaining
                    };
                    match TcpStream::connect_timeout(&address, slice) {
                        Ok(_) => return Ok(true),
                        Err(err) if err.kind() == std::io::ErrorKind::TimedOut => continue,
                        Err(_) => break,
                    }
                }
            }
            Ok(false)
        }
    }

    pub fn status(&self) -> Result<(ResourceState, Health)> {
        self.observation(None, false)
    }

    pub fn observation(
        &self,
        snapshot: Option<&super::DockerSnapshot>,
        defer: bool,
    ) -> Result<(ResourceState, Health)> {
        let (state, health) = match self.r.placement.method {
            ControlMethod::Compose => self.compose_status(snapshot)?,
            ControlMethod::Command => (ResourceState::Manual, Health::Unchecked),
            _ => (
                if self.pid()?.is_some() {
                    ResourceState::Running
                } else {
                    ResourceState::Stopped
                },
                Health::Unchecked,
            ),
        };
        let h = &self.r.raw["healthcheck"];
        if state == ResourceState::Running && !h.is_null() && h["compose"] != true {
            if defer {
                return Ok((state, Health::Unchecked));
            }
            return self.check_health();
        }
        Ok((state, health))
    }

    pub fn check_health(&self) -> Result<(ResourceState, Health)> {
        let health = if self.probe(&self.r.raw["healthcheck"]).unwrap_or(false) {
            Health::Healthy
        } else {
            Health::Unhealthy
        };
        // The child can exit while another process answers the probe.
        if self.r.placement.method == ControlMethod::Local && self.pid()?.is_none() {
            return Ok((ResourceState::Stopped, Health::Unchecked));
        }
        Ok((ResourceState::Running, health))
    }

    pub fn wait(&self, condition: Readiness) -> Result<()> {
        self.wait_with(condition, || Ok(()))
    }

    pub(super) fn wait_with(
        &self,
        condition: Readiness,
        mut tick: impl FnMut() -> Result<()>,
    ) -> Result<()> {
        progress::check()?;
        if self.r.placement.method == ControlMethod::Command && !self.r.placement.readonly {
            return Ok(());
        }
        let h = &self.r.raw["healthcheck"];
        let tries = if condition == Readiness::Healthy {
            h["retries"].as_u64().unwrap_or(5)
        } else {
            1
        };
        for i in 0..tries {
            if i > 0 {
                let interval = duration(&h["interval"], 1);
                let began = Instant::now();
                while began.elapsed() < interval {
                    progress::check()?;
                    tick()?;
                    thread::sleep(
                        interval
                            .saturating_sub(began.elapsed())
                            .min(Duration::from_millis(100)),
                    );
                }
            }
            progress::check()?;
            let (state, health) = self.status()?;
            progress::check()?;
            tick()?;
            let satisfied = Dependency::satisfied(condition, state, health);
            if tries > 1 && (i > 0 || !satisfied) {
                progress::emit(
                    &self.r.name,
                    Stage::Waiting,
                    Diagnostic::readiness_check(i + 1, tries, state, health),
                );
            }
            if self.r.placement.method == ControlMethod::Local && state == ResourceState::Stopped {
                bail!(Diagnostic::process_stopped().at(&self.r.name));
            }
            if satisfied {
                return Ok(());
            }
        }
        bail!(Diagnostic::dependency_not_ready(condition).at(&self.r.name))
    }
}
