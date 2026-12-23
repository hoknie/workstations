use super::{
    environment::{Environment, expand},
    progress,
    ssh::{quote, ssh},
};
use anyhow::{Context, Result, bail, ensure};
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use serde_json::Value;
use std::os::unix::process::ExitStatusExt;
use workspaces::Diagnostic;

pub enum StartOutcome {
    Started,
    AlreadyRunning,
    Output(String),
}
use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom},
    net::{TcpStream, ToSocketAddrs},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use workspaces::{Resource, items, strings, text};

pub struct Runtime<'a> {
    pub r: &'a Resource,
    pub env: Environment,
    pub state: PathBuf,
}
fn duration(v: &Value, default: u64) -> Duration {
    let s = text(v);
    let n = s
        .trim_end_matches(['m', 's'])
        .parse::<u64>()
        .unwrap_or(default);
    if s.ends_with("ms") {
        Duration::from_millis(n)
    } else if s.ends_with('m') {
        Duration::from_secs(n.saturating_mul(60))
    } else {
        Duration::from_secs(n)
    }
}
fn identity(pid: i32) -> Result<Option<String>> {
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
impl Runtime<'_> {
    fn pid(&self) -> Result<Option<i32>> {
        let path = self.state.with_extension("pid");
        if !path.try_exists()? {
            return Ok(None);
        }
        let line = fs::read_to_string(path)?;
        let pid = line
            .split_whitespace()
            .next()
            .context(Diagnostic::empty_pid())?
            .parse()?;
        Ok((identity(pid)?.as_ref() == Some(&line)).then_some(pid))
    }
    fn expand(&self, s: &str) -> Result<String> {
        expand(s, &self.env.vars)
    }
    fn local(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .envs(&self.env.child)
            .current_dir(&self.env.cwd)
            .stdin(Stdio::null());
        cmd
    }
    fn sensitive(key: &str) -> bool {
        let key = key.to_ascii_uppercase();
        [
            "SECRET",
            "TOKEN",
            "PASS",
            "KEY",
            "CREDENTIAL",
            "AUTH",
            "DATABASE_URL",
            "DSN",
            "COOKIE",
            "PRIVATE",
        ]
        .iter()
        .any(|part| key.contains(part))
    }
    pub fn displayable(&self, key: &str, value: &str) -> bool {
        !Self::sensitive(key) && !value.contains(['@', '\n', '\r']) && self.redact(value) == value
    }
    fn redact(&self, text: &str) -> String {
        let mut result = text.to_owned();
        for (key, value) in self.env.vars.iter().chain(&self.env.child) {
            if !value.is_empty() && (Self::sensitive(key) || self.env.private.contains(key)) {
                result = result.replace(value, "[redacted]");
            }
        }
        result
    }
    fn report_line(&self, line: Option<&str>) {
        if self.r.control["permissions"]["logs"] == false {
            return;
        }
        let Some(line) = line else {
            progress::emit(&self.r.name, "log", Diagnostic::oversized_line());
            return;
        };
        static SENSITIVE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(
            r"(?i)\b(?:bearer\s+\S+|eyJ[\w-]+\.[\w-]+\.[\w-]+|(?:[\w-]*(?:password|token|secret|api_key|credential)[\w-]*)[[:punct:]\s]*[:=].*)"
        ).unwrap()
        });
        let clean = self.redact(line);
        progress::log(&self.r.name, &SENSITIVE.replace_all(&clean, "[redacted]"));
    }
    fn execute(&self, args: Vec<String>, stream: bool) -> Result<String> {
        let observe = |line: Option<&str>| {
            if stream {
                self.report_line(line);
            }
        };
        let out = if let Some((host, port)) = &self.env.ssh {
            let mut cmd = ssh(host, *port)?;
            cmd.arg("sh -s");
            let mut script = String::from("set -e\n");
            let path = self.env.cwd.to_string_lossy();
            if let Some(rest) = path.strip_prefix("~/") {
                script += &format!("cd \"$HOME\"/{}\n", quote(rest))
            } else if !path.is_empty() {
                script += &format!("cd {}\n", quote(&path))
            }
            for (key, v) in &self.env.child {
                if !matches!(
                    key.as_str(),
                    "PATH"
                        | "HOME"
                        | "USER"
                        | "TMPDIR"
                        | "LANG"
                        | "SSH_AUTH_SOCK"
                        | "DOCKER_HOST"
                        | "DOCKER_CONTEXT"
                ) {
                    script += &format!("export {key}={}\n", quote(v));
                }
            }
            script += &format!(
                "exec {}\n",
                args.iter().map(|s| quote(s)).collect::<Vec<_>>().join(" ")
            );
            progress::output(&mut cmd, Some(script), observe)?
        } else {
            progress::output(self.local(&args[0]).args(&args[1..]), None, observe)?
        };
        ensure!(
            out.status.success(),
            match out.status.code() {
                Some(code) => Diagnostic::command_failed(&args[0],code),
                None => Diagnostic::command_signalled(&args[0],out.status.signal().unwrap_or_default()),
            }.at(&self.r.name)
        );
        let mut result = String::from_utf8_lossy(&out.stdout).into_owned();
        if args[0] != "docker" || args.iter().any(|a| a == "logs") {
            result.push_str(&String::from_utf8_lossy(&out.stderr))
        }
        if stream || args[0] != "docker" || args.iter().any(|s| s == "logs") {
            result = self.redact(&result);
        }
        Ok(result)
    }
    fn compose(&self, args: &[&str], include_services: bool) -> Result<String> {
        let c = &self.r.control;
        let mut cmd = vec![
            "docker".into(),
            "compose".into(),
            "-f".into(),
            self.expand(text(&c["file"]))?,
        ];
        if let Some(project) = c["project"].as_str() {
            cmd.extend(["-p".into(), self.expand(project)?]);
        }
        if let Some(f) = &self.env.file {
            cmd.extend(["--env-file".into(), f.clone()]);
        }
        cmd.extend(args.iter().map(|s| s.to_string()));
        if include_services {
            cmd.push("--".into());
            cmd.extend(strings(&c["services"]).map(String::from));
        }
        self.execute(cmd, !matches!(args.first(), Some(&"ps" | &"logs")))
    }
    fn compose_rows(&self) -> Result<Vec<Value>> {
        let raw = self.compose(&["ps", "--all", "--format", "json"], true)?;
        let rows: Vec<Value> = if raw.trim_start().starts_with('[') {
            serde_json::from_str(&raw)?
        } else {
            raw.lines()
                .filter(|s| !s.trim().is_empty())
                .map(serde_json::from_str)
                .collect::<Result<_, _>>()?
        };
        Ok(rows)
    }
    pub fn any_running(&self) -> Result<bool> {
        match self.r.method.as_str() {
            "compose" => Ok(self.compose_rows()?.iter().any(|r| {
                matches!(
                    r["State"].as_str(),
                    Some("running" | "paused" | "restarting")
                )
            })),
            "local" => Ok(self.pid()?.is_some()),
            _ => Ok(false),
        }
    }
    fn compose_status(&self) -> Result<(&'static str, &'static str)> {
        let rows = self.compose_rows()?;
        if rows.is_empty() {
            return Ok(("absent", ""));
        }
        if rows
            .iter()
            .all(|r| r["State"] == "exited" && r["ExitCode"] == 0)
        {
            return Ok(("exited", ""));
        }
        let all = strings(&self.r.control["services"]).all(|s| {
            rows.iter()
                .any(|r| r["Service"] == s && r["State"] == "running")
        });
        if !all {
            return Ok(if rows.iter().any(|r| r["State"] == "running") {
                ("running", "unhealthy")
            } else {
                ("stopped", "")
            });
        }
        let health = if rows.iter().any(|r| r["Health"] == "unhealthy") {
            "unhealthy"
        } else if rows.iter().any(|r| r["Health"] == "starting") {
            "starting"
        } else if rows.iter().all(|r| r["Health"] == "healthy") {
            "healthy"
        } else {
            ""
        };
        Ok(("running", health))
    }
    fn probe(&self, h: &Value) -> Result<bool> {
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
        let (state, mut health) = match self.r.method.as_str() {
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
            if self.r.method == "local" && self.pid()?.is_none() {
                return Ok(("stopped", ""));
            }
        }
        Ok((state, health))
    }
    pub fn wait(&self, condition: &str) -> Result<()> {
        self.wait_with(condition, || Ok(()))
    }
    fn wait_with(&self, condition: &str, mut tick: impl FnMut() -> Result<()>) -> Result<()> {
        progress::check()?;
        if self.r.method == "command" && !self.r.readonly {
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
            if self.r.method == "local" && state == "stopped" {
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
    pub fn task(&self, t: &Value) -> Result<String> {
        let command = self.expand(text(&t["command"]))?;
        if self.r.method == "compose" && t["target"] != "host" {
            let service = t["service"]
                .as_str()
                .unwrap_or(text(&self.r.control["services"][0]));
            self.compose(&["exec", "-T", "--", service, "sh", "-c", &command], false)
        } else {
            self.execute(vec!["sh".into(), "-c".into(), command], true)
        }
    }
    fn hooks(&self, event: &str) -> Result<()> {
        let hooks = items(&self.r.control["hooks"][event]).collect::<Vec<_>>();
        for (index, hook) in hooks.iter().enumerate() {
            progress::check()?;
            let message = match event {
                "before_start" => Diagnostic::before_start(index + 1, hooks.len()),
                "after_start" => Diagnostic::after_start(index + 1, hooks.len()),
                _ => Diagnostic::before_stop(index + 1, hooks.len()),
            };
            progress::emit(&self.r.name, "hook", message);
            self.task(hook)?;
        }
        Ok(())
    }
    pub fn start(&self) -> Result<StartOutcome> {
        progress::check()?;
        let cmd = self.expand(text(&self.r.control["run"]))?;
        match self.r.method.as_str() {
            "command" => {
                return self
                    .execute(vec!["sh".into(), "-c".into(), cmd], true)
                    .map(StartOutcome::Output);
            }
            "compose" => {
                self.hooks("before_start")?;
                let mut args = vec!["up", "-d"];
                if self.r.control["include_dependencies"] != true {
                    args.push("--no-deps")
                }
                if self.r.control["wait_healthy"] == true {
                    args.extend(["--wait", "--wait-timeout", "150"])
                }
                progress::emit(&self.r.name, "launch", Diagnostic::starting_compose());
                self.compose(&args, true)?;
            }
            _ => {
                ensure!(self.env.ssh.is_none(), Diagnostic::ssh_local_unsupported());
                if self.pid()?.is_some() {
                    return Ok(StartOutcome::AlreadyRunning);
                }
                if self.r.control["wait_healthy"] == true
                    && self.probe(&self.r.raw["healthcheck"])?
                {
                    bail!(Diagnostic::port_conflict().at(&self.r.name));
                }
                self.hooks("before_start")?;
                let log = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .mode(0o600)
                    .open(self.state.with_extension("log"))?;
                let offset = log.metadata()?.len();
                progress::check()?;
                progress::emit(&self.r.name, "launch", Diagnostic::starting_process());
                let log = super::log_capture::writer(log)?;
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
        if self.r.method == "compose" {
            self.hooks("after_start")?;
        }
        Ok(StartOutcome::Started)
    }
    fn finish_local(&self, offset: u64) -> Result<()> {
        if self.r.control["wait_healthy"] == true {
            if progress::active() && self.r.control["permissions"]["logs"] != false {
                let mut file = fs::File::open(self.state.with_extension("log"))?;
                file.seek(SeekFrom::Start(offset))?;
                let mut lines = progress::Lines::default();
                let result = self.wait_with("healthy", || {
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
                self.wait("healthy")?;
            }
        }
        self.hooks("after_start")
    }
    pub fn stop(&self) -> Result<()> {
        if self.r.method == "compose" {
            self.hooks("before_stop")?;
            self.compose(&["stop"], true)?;
        } else if let Some(pid) = self.pid()? {
            self.hooks("before_stop")?;
            let stop = &self.r.control["stop"];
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
    pub fn logs(&self, offset: u16) -> Result<Value> {
        let count = (usize::from(offset) + 101).to_string();
        let output = if self.r.method == "compose" {
            self.compose(
                &["logs", "--no-color", "--timestamps", "--tail", &count],
                true,
            )?
        } else {
            let log = self.state.with_extension("log");
            if !log.try_exists()? {
                String::new()
            } else {
                self.execute(
                    vec!["tail".into(), "-n".into(), count, log.display().to_string()],
                    false,
                )?
            }
        };
        Ok(log_page(&output, offset))
    }
}

// Compose applies --tail to each service. Page the combined stream from its end.
fn log_page(output: &str, offset: u16) -> Value {
    let mut lines = output.lines().rev();
    let boundary = offset
        .checked_sub(1)
        .and_then(|index| lines.nth(usize::from(index)));
    let mut page = lines.by_ref().take(100).collect::<Vec<_>>();
    page.reverse();
    let bounded = |line: &str| {
        let prefix = "[ws 00:00:00.000Z] ".len();
        let stamped =
            line.starts_with("[ws ") && line.get(..prefix).is_some_and(|s| s.ends_with("Z] "));
        line.chars()
            .take(if stamped { 4096 + prefix } else { 4096 })
            .collect::<String>()
    };
    let mut text = String::new();
    for line in page {
        text.push_str(&bounded(line));
        text.push('\n');
    }
    serde_json::json!({"output":text,"has_more":offset<=u16::MAX-100 && lines.next().is_some(),"boundary":boundary.map(bounded)})
}

#[cfg(test)]
mod log_tests {
    use super::log_page;
    #[test]
    fn pages_from_end_without_repeating_boundary() {
        let text = (1..=253).map(|n| format!("{n}\n")).collect::<String>();
        for (offset, start, end, more) in [
            (0, 154, 253, true),
            (100, 54, 153, true),
            (200, 1, 53, false),
        ] {
            let page = log_page(&text, offset);
            let expected = (start..=end).map(|n| format!("{n}\n")).collect::<String>();
            assert_eq!(page["output"], expected);
            assert_eq!(page["has_more"], more);
            if offset != 0 {
                assert_eq!(page["boundary"], (end + 1).to_string());
            }
        }
        assert_eq!(log_page("", 0)["has_more"], false);
    }
}
