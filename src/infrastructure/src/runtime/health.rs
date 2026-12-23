use crate::progress;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use workspaces::Diagnostic;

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

    pub fn status(&self) -> Result<(&'static str, &'static str)> {
        let (state, mut health) = match self.r.placement.method.as_str() {
            "compose" => self.compose_status()?,
            "command" => ("manual", ""),
            _ => (
                if self.pid()?.is_some() {
                    "running"
                } else {
                    "stopped"
                },
                "",
            ),
        };
        let h = &self.r.raw["healthcheck"];
        if state == "running" && !h.is_null() && h["compose"] != true {
            health = if self.probe(h).unwrap_or(false) {
                "healthy"
            } else {
                "unhealthy"
            };
            // The child can exit while another process answers the probe.
            if self.r.placement.method == "local" && self.pid()?.is_none() {
                return Ok(("stopped", ""));
            }
        }
        Ok((state, health))
    }

    pub fn wait(&self, condition: &str) -> Result<()> {
        self.wait_with(condition, || Ok(()))
    }

    pub(super) fn wait_with(
        &self,
        condition: &str,
        mut tick: impl FnMut() -> Result<()>,
    ) -> Result<()> {
        progress::check()?;
        if self.r.placement.method == "command" && !self.r.placement.readonly {
            return Ok(());
        }
        let h = &self.r.raw["healthcheck"];
        let tries = if condition == "healthy" {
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
            if tries > 1 {
                progress::emit(
                    &self.r.name,
                    "waiting",
                    Diagnostic::readiness_check(i + 1, tries, state, health),
                );
            }
            if self.r.placement.method == "local" && state == "stopped" {
                bail!(Diagnostic::process_stopped().at(&self.r.name));
            }
            if match condition {
                "completed" => state == "exited",
                "healthy" => health == "healthy",
                "started" => state == "running",
                _ => state == "running" && matches!(health, "" | "healthy"),
            } {
                return Ok(());
            }
        }
        bail!(Diagnostic::dependency_not_ready(condition).at(&self.r.name))
    }
}
