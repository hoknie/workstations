use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use workspaces::Diagnostic;
use workspaces::{Resource, Workspace, fields, strings, text};

pub type Vars = BTreeMap<String, String>;
pub struct Environment {
    pub cwd: PathBuf,
    pub child: Vars,
    pub private: std::collections::BTreeSet<String>,
    pub vars: Vars,
    pub ssh: Option<(String, u64)>,
    pub file: Option<String>,
}

fn dotenv(path: &Path) -> Result<Vars> {
    let mut vars = Vars::new();
    for pair in dotenvy::from_path_iter(path).with_context(|| path.display().to_string())? {
        let (key, value) = pair.map_err(|_| Diagnostic::invalid_dotenv(path.to_string_lossy()))?;
        vars.insert(key, value);
    }
    Ok(vars)
}
static EXPR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{([^{}]+)\}").unwrap());
pub fn expand(input: &str, vars: &Vars) -> Result<String> {
    let mut value = input.to_owned();
    for _ in 0..32 {
        if !EXPR.is_match(&value) {
            return Ok(value);
        }
        let mut next = String::new();
        let mut offset = 0;
        for capture in EXPR.captures_iter(&value) {
            let m = capture.get(0).unwrap();
            next.push_str(&value[offset..m.start()]);
            let expr = &capture[1];
            let fallback = expr.split_once(":-");
            let (key, default) = fallback.unwrap_or((expr, ""));
            let (key, required) = key
                .split_once(":?")
                .map_or((key, false), |(k, _)| (k, true));
            let val = vars.get(key).filter(|v| !v.is_empty());
            ensure!(
                val.is_some() || (!required && (!key.contains('.') || fallback.is_some())),
                Diagnostic::missing_variable(key)
            );
            next.push_str(val.map_or(default, String::as_str));
            ensure!(next.len() < 1048576, Diagnostic::expansion_too_large());
            offset = m.end();
        }
        next.push_str(&value[offset..]);
        value = next;
    }
    bail!(Diagnostic::cyclic_substitution())
}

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
            !r.remote,
            Diagnostic::remote_scope_unavailable(&r.scope).at(&r.name)
        );
        let c = &r.control;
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
        let cwd = if let Some(connection) = c["connection"].as_str() {
            let conn = &self.doc["connections"][connection];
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
            if d.remote {
                for (key, url) in self.peers.endpoints(d) {
                    vars.insert(format!("{prefix}.endpoints.{key}.url"), url);
                }
                continue;
            }
            if r.readonly {
                continue;
            }
            for (key, v) in fields(&d.raw["endpoints"]) {
                vars.insert(
                    format!("{prefix}.endpoints.{key}.url"),
                    text(&v["url"]).into(),
                );
            }
            for key in strings(&d.control["env"]["provide"]) {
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
            file,
        })
    }
}

fn root_vars(root: &Path, env: &Value) -> Result<Vars> {
    let mut vars = Vars::new();
    if let Some(template) = env["template"].as_str() {
        vars.extend(dotenv(&root.join(template))?)
    }
    let path = root.join(env["file"].as_str().unwrap_or(".env"));
    if path.try_exists()? || (env["file"].is_string() && env["template"].is_null()) {
        vars.extend(dotenv(&path)?);
    }
    Ok(vars)
}

pub fn initialize(root: &Path, env: &Value) -> Result<PathBuf> {
    use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
    use uuid::Uuid;
    let path = root.join(env["file"].as_str().unwrap_or(".env"));
    let template = env["template"]
        .as_str()
        .context("workspace has no env.template")?;
    let exists = path.try_exists()?;
    let mut content = fs::read_to_string(if exists {
        path.clone()
    } else {
        root.join(template)
    })?;
    let vars = root_vars(root, env)?;
    let mut changed = !exists;
    for key in strings(&env["generate"]) {
        if vars.get(key).is_some_and(|s| !s.is_empty()) {
            continue;
        }
        let value = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        content = content
            .lines()
            .filter(|line| !line.split_once('=').is_some_and(|(k, _)| k.trim() == key))
            .collect::<Vec<_>>()
            .join("\n");
        if !content.is_empty() {
            content.push('\n')
        }
        content.push_str(&format!("{key}={value}\n"));
        changed = true;
    }
    if changed {
        let tmp = path.with_extension(Uuid::new_v4().simple().to_string());
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(tmp, &path)?;
    }
    Ok(path)
}
