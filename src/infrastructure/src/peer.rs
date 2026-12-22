use crate::environment::{ContextEnv, expand};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};
use workspaces::Diagnostic;
use workspaces::{Resource, fields, items, text};

#[derive(Default)]
pub struct PeerSnapshot {
    pub resources: BTreeMap<String, Value>,
    pub errors: BTreeMap<String, Diagnostic>,
}

fn fetch(env: &ContextEnv<'_>, scope: &str) -> Result<Value> {
    let vars = env.global()?;
    let location = &env.doc["scopes"]["registry"][scope];
    let token = expand(text(&location["api_key"]), &vars)?;
    ensure!(
        !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic()),
        Diagnostic::invalid_access_key()
    );
    let base = expand(text(&location["url"]), &vars)?;
    ensure!(
        base.starts_with("https://") && !base.contains(['@', '?', '#']),
        Diagnostic::https_required()
    );
    let instance = expand(text(&location["instance"]), &vars)?;
    let url = format!("{}/api/v1/snapshot", base.trim_end_matches('/'));
    let mut curl = Command::new("curl");
    curl.arg("-q");
    if let Some(path) = location["ca_file"].as_str() {
        let cert = env.root.join(expand(path, &vars)?);
        ensure!(cert.is_file(), Diagnostic::peer_ca_missing());
        curl.arg("--cacert").arg(cert);
    }
    let mut child = curl
        .args([
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "6",
            "--max-filesize",
            "4194304",
            "--globoff",
            "--header",
            "@-",
            "--",
            &url,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    writeln!(child.stdin.take().unwrap(), "Authorization: Bearer {token}")?;
    let out = child.wait_with_output()?;
    ensure!(out.status.success(), Diagnostic::peer_unavailable());
    let data: Value = serde_json::from_slice(&out.stdout)?;
    ensure!(
        instance.is_empty() || data["instance"] == instance,
        Diagnostic::instance_mismatch()
    );
    Ok(data)
}

impl PeerSnapshot {
    pub fn collect(env: &ContextEnv<'_>, names: &[String]) -> Self {
        let mut result = Self::default();
        let mut scopes = BTreeMap::new();
        for name in names {
            let Some(r) = env.ws.resources.get(name).filter(|r| r.remote) else {
                continue;
            };
            let data = scopes
                .entry(&r.scope)
                .or_insert_with(|| fetch(env, &r.scope));
            match data {
                Ok(value) => {
                    if let Some(row) = items(&value["services"]).find(|row| {
                        row["name"] == r.name
                            && row["kind"]
                                == if r.kind == "services" {
                                    "app"
                                } else {
                                    "docker"
                                }
                    }) {
                        result.resources.insert(r.name.clone(), row.clone());
                    }
                }
                Err(e) => {
                    result
                        .errors
                        .insert(r.scope.clone(), Diagnostic::from_error(e));
                }
            }
        }
        result
    }
    pub fn status(&self, r: &Resource) -> Result<(&'static str, &'static str)> {
        if let Some(reason) = self.errors.get(&r.scope) {
            anyhow::bail!(reason.clone().at(&r.scope))
        }
        let row = self
            .resources
            .get(&r.name)
            .with_context(|| Diagnostic::not_published(&r.name, &r.scope))?;
        let state = match text(&row["state"]) {
            "running" => "running",
            "stopped" => "stopped",
            "absent" => "absent",
            "exited" => "exited",
            _ => "unknown",
        };
        let health = match text(&row["health"]) {
            "healthy" => "healthy",
            "starting" => "starting",
            "unhealthy" => "unhealthy",
            "" => "",
            _ => "unhealthy",
        };
        Ok((state, health))
    }
    pub fn endpoints(&self, r: &Resource) -> BTreeMap<String, String> {
        self.resources
            .get(&r.name)
            .map(|v| {
                fields(&v["endpoints"])
                    .filter_map(|(k, v)| {
                        let url = text(v);
                        (!url.is_empty()
                            && url
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b":/._-[]%~".contains(&b)))
                        .then(|| (k.clone(), url.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}
