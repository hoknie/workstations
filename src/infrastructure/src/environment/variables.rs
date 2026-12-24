use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use workspaces::Diagnostic;
use workspaces::strings;

pub type Vars = BTreeMap<String, String>;
pub(crate) fn dotenv(path: &Path) -> Result<Vars> {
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

pub(super) fn root_vars(root: &Path, env: &Value) -> Result<Vars> {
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
