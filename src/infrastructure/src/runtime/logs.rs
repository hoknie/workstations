use anyhow::Result;
use serde_json::Value;
use workspaces::ControlMethod;

use super::{Runtime, pagination::log_page};

impl Runtime<'_> {
    pub fn logs(&self, offset: u16) -> Result<Value> {
        let count = (usize::from(offset) + 101).to_string();
        let output = if self.r.placement.method == ControlMethod::Compose {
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

impl Runtime<'_> {
    pub fn stream_logs(
        &self,
        tail: usize,
        follow: bool,
        print: impl Fn(&str) -> Result<()>,
    ) -> Result<()> {
        use std::io::{BufRead, BufReader, Write};
        use std::process::Stdio;
        use workspaces::{Diagnostic, strings};
        let mut args;
        if self.r.placement.method == ControlMethod::Compose {
            args = self.compose_command()?;
            args.extend(["logs", "--no-color", "--timestamps", "--tail"].map(String::from));
            args.push(tail.to_string());
            if follow {
                args.push("--follow".into());
            }
            args.push("--".into());
            args.extend(strings(&self.r.placement.control["services"]).map(String::from));
        } else {
            let log = self.state.with_extension("log");
            let mut count = tail.to_string();
            while !log.try_exists()? {
                if !follow {
                    return Ok(());
                }
                count = "+1".into();
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            args = vec!["tail".into(), "-n".into(), count];
            if follow {
                args.push("-F".into());
            }
            args.push(log.display().to_string());
        }
        let (mut cmd, script) = self.command_for(&args)?;
        if script.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let result = std::thread::scope(|scope| -> Result<()> {
            let stderr = child.stderr.take().unwrap();
            scope.spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    eprintln!("[{}] {}", self.r.name, self.redact(&line));
                }
            });
            let read = (|| -> Result<()> {
                if let Some(script) = script {
                    child.stdin.take().unwrap().write_all(script.as_bytes())?;
                }
                for bytes in BufReader::new(child.stdout.take().unwrap()).split(b'\n') {
                    print(&self.redact(&String::from_utf8_lossy(&bytes?)))?;
                }
                Ok(())
            })();
            if read.is_err() {
                let _ = child.kill();
            }
            read
        });
        let status = child.wait()?;
        result?;
        anyhow::ensure!(
            status.success(),
            Diagnostic::command_failed(&args[0], status.code().unwrap_or(1)).at(&self.r.name)
        );
        Ok(())
    }
}
