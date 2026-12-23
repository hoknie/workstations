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

pub fn operate(env: &ContextEnv<'_>, r: &Resource, action: &str, offset: u16) -> Result<Value> {
    let data = fetch(env, &r.scope, Some((&r.name, action, offset)))?;
    if action == "logs" {
        ensure!(
            data["output"].is_string() && data["has_more"].is_boolean(),
            Diagnostic::peer_unavailable()
        );
        Ok(
            serde_json::json!({"output":data["output"],"has_more":data["has_more"],"boundary":data["boundary"]}),
        )
    } else {
        ensure!(data["ok"] == true, Diagnostic::peer_unavailable());
        Ok(data)
    }
}
fn fetch(env: &ContextEnv<'_>, scope: &str, request: Option<(&str, &str, u16)>) -> Result<Value> {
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
    let endpoint = if request.is_some() {
        "resource"
    } else {
        "snapshot"
    };
    let url = format!("{}/api/v1/{endpoint}", base.trim_end_matches('/'));
    let mut curl = Command::new("curl");
    curl.arg("-q");
    if let Some(path) = location["ca_file"].as_str() {
        let cert = env.root.join(expand(path, &vars)?);
        ensure!(cert.is_file(), Diagnostic::peer_ca_missing());
        curl.arg("--cacert").arg(cert);
    }
    if let Some((resource, action, log_offset)) = request {
        let body = serde_json::json!({"resource":resource,"action":action,"instance":instance,"log_offset":log_offset});
        curl.args([
            "--header",
            "Content-Type: application/json",
            "--write-out",
            "\n%{http_code}",
            "--data-binary",
        ])
        .arg(body.to_string());
    }
    let mut child = curl
        .args([
            if request.is_some() { "-sS" } else { "-fsS" },
            "--proto",
            "=https",
            "--max-time",
            if request.is_some_and(|(_, action, _)| action != "logs") {
                "300"
            } else {
                "6"
            },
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
    let payload = if request.is_some() {
        let cut = out
            .stdout
            .iter()
            .rposition(|&b| b == b'\n')
            .context(Diagnostic::peer_unavailable())?;
        match &out.stdout[cut + 1..] {
            b"403" | b"401" => anyhow::bail!(Diagnostic::access_denied()),
            b"409" => {
                if let Ok(body) = serde_json::from_slice::<Value>(&out.stdout[..cut])
                    && body["error"]["code"] == "resource_in_use"
                    && let Some(id) = body["error"]["params"]["consumer"].as_str()
                    && !id.is_empty()
                    && id.len() <= 256
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-.:".contains(&b))
                {
                    anyhow::bail!(Diagnostic::resource_in_use(id))
                }
                anyhow::bail!(Diagnostic::execution_failed())
            }
            b"200" => &out.stdout[..cut],
            _ => anyhow::bail!(Diagnostic::peer_unavailable()),
        }
    } else {
        &out.stdout[..]
    };
    ensure!(out.status.success(), Diagnostic::peer_unavailable());
    let data: Value = serde_json::from_slice(payload)?;
    ensure!(
        request.is_some() || instance.is_empty() || data["instance"] == instance,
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
                .or_insert_with(|| fetch(env, &r.scope, None));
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
