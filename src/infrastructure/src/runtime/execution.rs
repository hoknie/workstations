use crate::{
    environment::expand,
    progress,
    ssh::{quote, ssh},
};
use anyhow::{Context, Result, ensure};
use workspaces::Diagnostic;
use workspaces::Stage;

use std::{
    fs::{self},
    os::unix::process::ExitStatusExt,
    process::{Command, Stdio},
};

use super::{Runtime, identity::identity};

impl Runtime<'_> {
    pub(super) fn pid(&self) -> Result<Option<i32>> {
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

    pub(super) fn expand(&self, s: &str) -> Result<String> {
        expand(s, &self.env.vars)
    }

    pub(super) fn local(&self, program: &str) -> Command {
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

    pub(super) fn redact(&self, text: &str) -> String {
        let mut result = text.to_owned();
        for (key, value) in self.env.vars.iter().chain(&self.env.child) {
            if !value.is_empty() && (Self::sensitive(key) || self.env.private.contains(key)) {
                result = result.replace(value, "[redacted]");
            }
        }
        result
    }

    pub(super) fn report_line(&self, line: Option<&str>) {
        if self.r.placement.control["permissions"]["logs"] == false {
            return;
        }
        let Some(line) = line else {
            progress::emit(&self.r.name, Stage::Log, Diagnostic::oversized_line());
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

    pub(super) fn command_for(&self, args: &[String]) -> Result<(Command, Option<String>)> {
        if let Some((host, port)) = &self.env.ssh {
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
            Ok((cmd, Some(script)))
        } else {
            let mut cmd = self.local(&args[0]);
            cmd.args(&args[1..]);
            Ok((cmd, None))
        }
    }

    pub(super) fn execute(&self, args: Vec<String>, stream: bool) -> Result<String> {
        let observe = |line: Option<&str>| {
            if stream {
                self.report_line(line);
            }
        };
        let (mut cmd, script) = self.command_for(&args)?;
        let out = progress::output(&mut cmd, script, observe)?;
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
}
