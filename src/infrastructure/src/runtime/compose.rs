pub(super) mod docker_snapshot;
use anyhow::Result;
use serde_json::Value;
use workspaces::ControlMethod;
use workspaces::{Health, ResourceState};

use workspaces::{strings, text};

use super::Runtime;

impl Runtime<'_> {
    pub(super) fn compose(&self, args: &[&str], include_services: bool) -> Result<String> {
        let mut cmd = self.compose_command()?;
        cmd.extend(args.iter().map(|s| s.to_string()));
        if include_services {
            cmd.push("--".into());
            cmd.extend(strings(&self.r.placement.control["services"]).map(String::from));
        }
        self.execute(cmd, !matches!(args.first(), Some(&"ps" | &"logs")))
    }

    pub(super) fn compose_command(&self) -> Result<Vec<String>> {
        let c = &self.r.placement.control;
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
        Ok(cmd)
    }

    pub(super) fn compose_rows(&self) -> Result<Vec<Value>> {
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
        match self.r.placement.method {
            ControlMethod::Compose => Ok(self.compose_rows()?.iter().any(|r| {
                matches!(
                    text(&r["State"]).parse(),
                    Ok(ResourceState::Running | ResourceState::Paused | ResourceState::Restarting)
                )
            })),
            ControlMethod::Local => Ok(self.pid()?.is_some()),
            _ => Ok(false),
        }
    }

    /// A partially running Compose resource still needs its missing services.
    pub fn fully_running(&self) -> Result<bool> {
        match self.r.placement.method {
            ControlMethod::Compose => Ok(self.all_services_running(&self.compose_rows()?)),
            ControlMethod::Local => Ok(self.pid()?.is_some()),
            _ => Ok(false),
        }
    }

    fn all_services_running(&self, rows: &[Value]) -> bool {
        strings(&self.r.placement.control["services"]).all(|s| {
            rows.iter()
                .any(|r| r["Service"] == s && r["State"] == ResourceState::Running.as_ref())
        })
    }

    pub(super) fn compose_status(
        &self,
        snapshot: Option<&super::DockerSnapshot>,
    ) -> Result<(ResourceState, Health)> {
        let rows = match snapshot.and_then(|s| s.rows(self)) {
            Some(rows) => rows,
            None => self.compose_rows()?,
        };
        if rows.is_empty() {
            return Ok((ResourceState::Absent, Health::Unchecked));
        }
        if rows
            .iter()
            .all(|r| r["State"] == ResourceState::Exited.as_ref() && r["ExitCode"] == 0)
        {
            return Ok((ResourceState::Exited, Health::Unchecked));
        }
        if !self.all_services_running(&rows) {
            return Ok(
                if rows
                    .iter()
                    .any(|r| r["State"] == ResourceState::Running.as_ref())
                {
                    (ResourceState::Running, Health::Unhealthy)
                } else {
                    (ResourceState::Stopped, Health::Unchecked)
                },
            );
        }
        let health = if rows
            .iter()
            .any(|r| r["Health"] == Health::Unhealthy.as_ref())
        {
            Health::Unhealthy
        } else if rows
            .iter()
            .any(|r| r["Health"] == Health::Starting.as_ref())
        {
            Health::Starting
        } else if rows.iter().all(|r| r["Health"] == Health::Healthy.as_ref()) {
            Health::Healthy
        } else {
            Health::Unchecked
        };
        Ok((ResourceState::Running, health))
    }
}
