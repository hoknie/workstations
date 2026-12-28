mod docker_commands;

use super::Runtime;
use crate::ssh::quote;
use anyhow::{Result, ensure};
use docker_commands::{docker_cli, valid_name};
use nix::unistd::{Gid, Group};
use serde_json::{Value, json};
use std::process::Command;
use workspaces::ControlMethod;
use workspaces::Operation as Op;
use workspaces::{Diagnostic, strings};

// Never request Config.Env, command lines or labels from Docker.
const FORMAT: &str = r#"{"id":{{json .Id}},"name":{{json .Name}},"hostname":{{json .Config.Hostname}},"image":{{json .Config.Image}},"runtime":{{json .HostConfig.Runtime}},"status":{{json .State.Status}},"started":{{json .State.StartedAt}},"ports":{{json .NetworkSettings.Ports}},"networks":{{json .NetworkSettings.Networks}},"mounts":{{json .Mounts}}}"#;

impl Runtime<'_> {
    pub fn details(&self) -> Result<Value> {
        let mut info = json!({});
        if self.r.permits(Op::Logs) {
            info["logs"] = json!(format!("ws logs --follow -- {}", quote(&self.r.name)));
        }
        if self.r.placement.method == ControlMethod::Compose {
            self.container_details(&mut info)?;
        } else {
            self.process_details(&mut info)?;
        }
        Ok(info)
    }

    fn process_details(&self, info: &mut Value) -> Result<()> {
        let log = self.state.with_extension("log");
        if self.r.permits(Op::Logs) && log.is_file() {
            info["file"] = json!(log);
        }
        let Some(pid) = self.pid()? else {
            return Ok(());
        };
        let out = Command::new("ps")
            .env("LC_ALL", "C")
            .args(["-A", "-o", "pid=,ppid=,user=,gid=,etime=,rss=,%cpu="])
            .output()?;
        ensure!(out.status.success(), Diagnostic::ps_failed(pid));
        let table = String::from_utf8(out.stdout)?;
        let mut children = std::collections::HashMap::<i32, Vec<i32>>::new();
        for line in table.lines() {
            let cols: Vec<_> = line.split_whitespace().collect();
            if let [id, parent, user, gid, elapsed, rss, cpu] = cols.as_slice()
                && let (Ok(id), Ok(parent)) = (id.parse::<i32>(), parent.parse::<i32>())
            {
                children.entry(parent).or_default().push(id);
                if id == pid {
                    // Resolve the process's effective group, which can differ from the user's default.
                    let group = gid
                        .parse()
                        .ok()
                        .and_then(|id| Group::from_gid(Gid::from_raw(id)).ok().flatten())
                        .map(|entry| entry.name);
                    info["process"] = json!({
                        "pid": pid, "parent": parent, "user": user,
                        "group": group.as_deref().unwrap_or(gid),
                        "elapsed": elapsed, "rss": rss, "cpu_percent": cpu.parse::<f64>().ok()
                    });
                }
            }
        }
        if info["process"].is_object() && self.pid()? == Some(pid) {
            let mut queue = vec![pid];
            let mut count = 0;
            while let Some(id) = queue.pop() {
                if let Some(ids) = children.remove(&id) {
                    count += ids.len();
                    queue.extend(ids);
                }
            }
            info["process"]["children"] = json!(count);
        } else {
            info["process"] = Value::Null;
        }
        Ok(())
    }

    fn container_details(&self, info: &mut Value) -> Result<()> {
        let rows = self.compose_rows()?;
        let mut containers = Vec::new();
        let docker = docker_cli(
            self.env.ssh.as_ref().map(|(target, _)| target.as_str()),
            &self.env.docker,
        )
        .filter(|cli| self.redact(cli) == *cli);
        let services = &self.r.placement.control["services"];
        let ids: Vec<_> = rows
            .iter()
            .filter(|row| strings(services).any(|s| row["Service"] == s))
            .filter_map(|row| row["ID"].as_str())
            .filter(|id| (12..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit()))
            .collect();
        if !ids.is_empty() {
            let mut args = vec![
                "docker".into(),
                "inspect".into(),
                "--type".into(),
                "container".into(),
                "--format".into(),
                FORMAT.into(),
            ];
            args.extend(ids.iter().map(|s| s.to_string()));
            let output = self.execute(args, false)?;
            for line in output.lines().filter(|s| !s.trim().is_empty()) {
                let raw: Value = serde_json::from_str(line)?;
                if !raw["id"].as_str().is_some_and(|s| {
                    s.len() == 64
                        && s.bytes().all(|b| b.is_ascii_hexdigit())
                        && ids.iter().any(|prefix| s.starts_with(prefix))
                }) {
                    continue;
                }
                let mut container = json!({});
                for key in [
                    "id", "name", "hostname", "image", "runtime", "started", "status",
                ] {
                    if let Some(value) = raw[key].as_str() {
                        container[key] = json!(self.redact(value.trim_start_matches('/')));
                    }
                }
                container["networks"] = json!(
                    workspaces::fields(&raw["networks"])
                        .map(|(name, n)| self
                            .redact(&format!(
                                "{} {} {}",
                                name,
                                workspaces::text(&n["IPAddress"]),
                                workspaces::text(&n["GlobalIPv6Address"])
                            ))
                            .trim()
                            .to_owned())
                        .collect::<Vec<_>>()
                );
                container["volumes"] = json!(
                    workspaces::items(&raw["mounts"])
                        .map(|m| self.redact(&format!(
                            "{} -> {} ({})",
                            workspaces::text(&m["Source"]),
                            workspaces::text(&m["Destination"]),
                            if m["RW"] == true { "rw" } else { "ro" }
                        )))
                        .collect::<Vec<_>>()
                );
                container["ports"] = json!(
                    workspaces::fields(&raw["ports"])
                        .map(|(port, bindings)| {
                            let hosts = workspaces::items(bindings)
                                .map(|v| {
                                    format!(
                                        "{}:{}",
                                        workspaces::text(&v["HostIp"]),
                                        workspaces::text(&v["HostPort"])
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(", ");
                            if hosts.is_empty() {
                                port.to_string()
                            } else {
                                format!("{hosts} -> {port}")
                            }
                        })
                        .collect::<Vec<_>>()
                );
                if let Some(cli) = &docker
                    && let Some(name) = container["name"]
                        .as_str()
                        .filter(|s| valid_name(s))
                        .map(str::to_owned)
                {
                    if self.r.permits(Op::Exec)
                        && raw["status"] == workspaces::ResourceState::Running.as_ref()
                    {
                        container["shell"] = json!(format!("{cli} exec -it {name} sh"));
                    }
                    if self.r.permits(Op::Logs) {
                        container["logs"] = json!(format!("{cli} logs --tail 100 -f {name}"));
                    }
                }
                containers.push(container);
            }
        }
        info["containers"] = json!(containers);
        Ok(())
    }
}
