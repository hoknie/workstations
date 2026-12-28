use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::path::{Path, PathBuf};
use workspaces::Diagnostic;
use workspaces::{Resource, Workspace, fields, strings, text};

use super::{
    DockerEndpoint, Environment, Vars,
    variables::{dotenv, expand, root_vars},
};

pub struct ContextEnv<'a> {
    pub root: &'a Path,
    pub doc: &'a Value,
    pub ws: &'a Workspace,
    pub peers: &'a crate::peer::PeerSnapshot,
    pub cli: &'a Vars,
}

impl ContextEnv<'_> {
    pub fn global(&self) -> Result<Vars> {
        let mut vars: Vars = std::env::vars().collect();
        let env = &self.doc["env"];
        vars.extend(root_vars(self.root, env)?);
        for layer in [&self.ws.profile["env"], env] {
            vars.extend(fields(&layer["vars"]).map(|(k, v)| (k.clone(), text(v).to_owned())));
        }
        vars.extend(self.cli.clone());
        Ok(vars)
    }

    pub fn resolve(&self, r: &Resource) -> Result<Environment> {
        ensure!(
            !r.placement.remote,
            Diagnostic::remote_scope_unavailable(&r.placement.scope).at(&r.name)
        );
        let c = &r.placement.control;
        let env = &c["env"];
        let global = &self.doc["env"];
        let mut vars: Vars = std::env::vars().collect();
        let root = root_vars(self.root, global)?;
        vars.extend(root.clone());
        let mut child = Vars::new();
        for key in [
            "PATH",
            "HOME",
            "USER",
            "TMPDIR",
            "LANG",
            "SSH_AUTH_SOCK",
            "DOCKER_HOST",
            "DOCKER_CONTEXT",
        ] {
            if let Ok(v) = std::env::var(key) {
                child.insert(key.into(), v);
            }
        }
        let mut explicit = Vars::new();
        for source in [env, &self.ws.profile["env"], global] {
            for (key, v) in fields(&source["vars"]) {
                explicit.insert(key.clone(), text(v).to_owned());
            }
        }
        explicit.extend(self.cli.clone());
        vars.extend(explicit.clone());
        let workspace = expand(text(&c["workspace"]), &vars)?;
        let mut ssh = None;
        let mut docker = DockerEndpoint::default();
        let cwd = if let Some(connection) = c["connection"].as_str() {
            let conn = &self.doc["connections"][connection];
            docker = DockerEndpoint::from_settings(&conn["docker"]);
            if let Some(host) = &mut docker.host {
                *host = expand(host, &vars)?;
            }
            let host = expand(text(&conn["host"]), &vars)?;
            let target = if let Some(user) = conn["user"].as_str() {
                format!("{user}@{host}")
            } else {
                host
            };
            ssh = Some((target, conn["port"].as_u64().unwrap_or(22)));
            PathBuf::from(workspace)
        } else if let Some(uri) = workspace.strip_prefix("ssh://") {
            let (host, path) = uri
                .split_once('/')
                .context(Diagnostic::invalid_ssh_workspace())?;
            let (target, port) = host.split_once(':').unwrap_or((host, "22"));
            ssh = Some((target.to_owned(), port.parse()?));
            PathBuf::from("/").join(path)
        } else if let Some(path) = workspace.strip_prefix("~/") {
            PathBuf::from(std::env::var("HOME")?).join(path)
        } else {
            self.root.join(workspace)
        };
        let file = env
            .as_str()
            .or(env["file"].as_str())
            .map(|s| expand(s, &vars))
            .transpose()?;
        if let Some(f) = &file
            && ssh.is_none()
        {
            let local = dotenv(&cwd.join(f))?;
            vars.extend(local);
            vars.extend(root);
            vars.extend(explicit.clone());
        }
        for dep in &r.dependencies {
            let d = self.ws.get(&dep.name)?;
            let prefix = format!("{}.{}", d.kind, d.name.trim_start_matches("i:"));
            if d.placement.remote {
                for (key, url) in self.peers.endpoints(d) {
                    vars.insert(format!("{prefix}.endpoints.{key}.url"), url);
                }
                continue;
            }
            if r.placement.readonly {
                continue;
            }
            for (key, v) in fields(&d.raw["endpoints"]) {
                vars.insert(
                    format!("{prefix}.endpoints.{key}.url"),
                    text(&v["url"]).into(),
                );
            }
            for key in strings(&d.placement.control["env"]["provide"]) {
                let reference = format!("{prefix}.env.{key}");
                if explicit.values().any(|v| v.contains(&reference))
                    || c.to_string().contains(&reference)
                {
                    let source = self.resolve(d)?;
                    let val = source
                        .vars
                        .get(key)
                        .context(Diagnostic::provided_variable_missing())?;
                    vars.insert(reference, expand(val, &source.vars)?);
                }
            }
        }
        for key in explicit
            .keys()
            .map(String::as_str)
            .chain(strings(&env["inherit"]))
        {
            if let Some(v) = vars.get(key) {
                child.insert(key.to_string(), expand(v, &vars)?);
            }
        }
        Ok(Environment {
            cwd,
            child,
            private: strings(&global["private"]).map(str::to_owned).collect(),
            vars,
            ssh,
            docker,
            file,
        })
    }
}
