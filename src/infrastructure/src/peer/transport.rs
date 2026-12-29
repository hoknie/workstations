use super::request::PeerRequest;
use super::snapshot_mode::Snapshot;
use crate::environment::{ContextEnv, expand};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};
use workspaces::Diagnostic;
use workspaces::text;

pub(super) fn fetch(
    env: &ContextEnv<'_>,
    scope: &str,
    request: Option<PeerRequest<'_>>,
) -> Result<Value> {
    request_snapshot(
        env,
        scope,
        request.map_or(Snapshot::Full, Snapshot::Command),
    )
}

pub(super) fn states(env: &ContextEnv<'_>, scope: &str) -> Result<Value> {
    request_snapshot(env, scope, Snapshot::Background)
}

fn request_snapshot(env: &ContextEnv<'_>, scope: &str, mode: Snapshot<'_>) -> Result<Value> {
    let background = matches!(mode, Snapshot::Background);
    let request = match mode {
        Snapshot::Command(r) => Some(r),
        _ => None,
    };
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
    if background {
        curl.args(["--header", "X-Workstation-States: 1"]);
    }
    if let Some(path) = location["ca_file"].as_str() {
        let cert = env.root.join(expand(path, &vars)?);
        ensure!(cert.is_file(), Diagnostic::peer_ca_missing());
        curl.arg("--cacert").arg(cert);
    }
    if let Some(request) = request {
        let body = request.payload(&instance);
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
            if request.is_some_and(|request| request.action != workspaces::Operation::Logs) {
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
