use crate::progress;
use anyhow::{Context, Result, bail, ensure};
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use serde_json::Value;
use workspaces::ControlMethod;
use workspaces::Diagnostic;
use workspaces::Stage;
use workspaces::{Hook, Readiness};

use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    thread,
    time::{Duration, Instant},
};
use workspaces::{items, text};

use super::{Runtime, StartOutcome, identity::identity, time::duration};

impl Runtime<'_> {
    pub fn task(&self, t: &Value) -> Result<String> {
        let command = self.expand(text(&t["command"]))?;
        if self.r.placement.method == ControlMethod::Compose
            && t["target"] != workspaces::TaskTarget::Host.as_ref()
        {
            let service = t["service"]
                .as_str()
                .unwrap_or(text(&self.r.placement.control["services"][0]));
            self.compose(&["exec", "-T", "--", service, "sh", "-c", &command], false)
        } else {
            self.execute(vec!["sh".into(), "-c".into(), command], true)
        }
    }

    fn hooks(&self, event: Hook) -> Result<()> {
        let hooks = items(&self.r.placement.control["hooks"][event.as_ref()]).collect::<Vec<_>>();
        for (index, hook) in hooks.iter().enumerate() {
            progress::check()?;
            let message = match event {
                Hook::BeforeStart => Diagnostic::before_start(index + 1, hooks.len()),
                Hook::AfterStart => Diagnostic::after_start(index + 1, hooks.len()),
                _ => Diagnostic::before_stop(index + 1, hooks.len()),
            };
            progress::emit(&self.r.name, Stage::Hook, message);
            self.task(hook)?;
        }
        Ok(())
    }

    pub fn start(&self, preserve_running: bool) -> Result<StartOutcome> {
        progress::check()?;
        let cmd = self.expand(text(&self.r.placement.control["run"]))?;
        match self.r.placement.method {
            ControlMethod::Command => {
                return self
                    .execute(vec!["sh".into(), "-c".into(), cmd], true)
                    .map(StartOutcome::Output);
            }
            ControlMethod::Compose => {
                self.hooks(Hook::BeforeStart)?;
                let mut args = vec!["up", "-d"];
                if preserve_running {
                    args.push("--no-recreate");
                }
                if self.r.placement.control["include_dependencies"] != true {
                    args.push("--no-deps")
                }
                if self.r.placement.control["wait_healthy"] == true {
                    args.extend(["--wait", "--wait-timeout", "150"])
                }
                progress::emit(&self.r.name, Stage::Launch, Diagnostic::starting_compose());
                self.compose(&args, true)?;
            }
            _ => {
                ensure!(self.env.ssh.is_none(), Diagnostic::ssh_local_unsupported());
                if self.pid()?.is_some() {
                    return Ok(StartOutcome::AlreadyRunning);
                }
                if self.r.placement.control["wait_healthy"] == true
                    && self.probe(&self.r.raw["healthcheck"])?
                {
                    bail!(Diagnostic::port_conflict().at(&self.r.name));
                }
                self.hooks(Hook::BeforeStart)?;
                let log = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .mode(0o600)
                    .open(self.state.with_extension("log"))?;
                let offset = log.metadata()?.len();
                progress::check()?;
                progress::emit(&self.r.name, Stage::Launch, Diagnostic::starting_process());
                let log = crate::log_capture::writer(log)?;
                let mut child = self
                    .local("sh")
                    .args(["-c", &cmd])
                    .process_group(0)
                    .stdout(log.try_clone()?)
                    .stderr(log)
                    .spawn()?;
                let pid = child.id() as i32;
                if let Err(error) = identity(pid)
                    .and_then(|line| line.context(Diagnostic::process_exited()))
                    .and_then(|line| Ok(fs::write(self.state.with_extension("pid"), line)?))
                {
                    let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
                    let _ = child.wait();
                    return Err(error);
                }
                thread::spawn(move || {
                    let _ = child.wait();
                });
                let result = self.finish_local(offset);
                if progress::cancelled() {
                    if self.pid()? == Some(pid) {
                        let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
                    }
                    progress::check()?;
                }
                result?;
            }
        }
        progress::check()?;
        if self.r.placement.method == ControlMethod::Compose {
            self.hooks(Hook::AfterStart)?;
        }
        Ok(StartOutcome::Started)
    }

    fn finish_local(&self, offset: u64) -> Result<()> {
        if self.r.placement.control["wait_healthy"] == true {
            if progress::active() && self.r.placement.control["permissions"]["logs"] != false {
                let mut file = fs::File::open(self.state.with_extension("log"))?;
                file.seek(SeekFrom::Start(offset))?;
                let mut lines = progress::Lines::default();
                let result = self.wait_with(Readiness::Healthy, || {
                    let mut buf = [0; 8192];
                    for _ in 0..16 {
                        let n = file.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        lines.push(&buf[..n], |line| self.report_line(line));
                    }
                    Ok(())
                });
                lines.finish(|line| self.report_line(line));
                result?;
            } else {
                self.wait(Readiness::Healthy)?;
            }
        }
        self.hooks(Hook::AfterStart)
    }

    pub fn stop(&self) -> Result<()> {
        if self.r.placement.method == ControlMethod::Compose {
            self.hooks(Hook::BeforeStop)?;
            self.compose(&["stop"], true)?;
        } else if let Some(pid) = self.pid()? {
            self.hooks(Hook::BeforeStop)?;
            let stop = &self.r.placement.control["stop"];
            let signal = if stop["signal"] == "SIGINT" {
                Signal::SIGINT
            } else {
                Signal::SIGTERM
            };
            if self.pid()? == Some(pid) {
                let group = Pid::from_raw(pid);
                killpg(group, signal)?;
                let start = Instant::now();
                while killpg(group, None).is_ok() {
                    if progress::cancelled() || start.elapsed() >= duration(&stop["timeout"], 10) {
                        killpg(group, Signal::SIGKILL)?;
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            }
            fs::remove_file(self.state.with_extension("pid"))?;
        }
        Ok(())
    }
}
