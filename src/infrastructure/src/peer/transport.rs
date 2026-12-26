use crate::environment::{ContextEnv, expand};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};
use workspaces::Diagnostic;
use workspaces::{Resource, text};

pub fn operate(
    env: &ContextEnv<'_>,
    r: &Resource,
    action: workspaces::Operation,
    offset: u16,
) -> Result<Value> {
    let data = fetch(env, &r.placement.scope, Some((&r.name, action, offset)))?;
    if action == workspaces::Operation::Logs {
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

pub(super) fn fetch(
    env: &ContextEnv<'_>,
    scope: &str,
    request: Option<(&str, workspaces::Operation, u16)>,
) -> Result<Value> {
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
            if request.is_some_and(|(_, action, _)| action != workspaces::Operation::Logs) {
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
                    && body["error"]["code"] == workspaces::DiagnosticCode::resource_in_use.as_ref()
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
