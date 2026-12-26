use super::{
    super::{Actor, Portal},
    client, projection, target,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use workspaces::Operation as Op;
use workspaces::{strings, text};

/// v1 peers never receive a local dashboard token, workspace path, browser
/// command or profile selector. A peer grant is always per exact resource.
pub(super) async fn request(
    p: &Portal,
    actor: &Actor,
    entry: &Value,
    q: &Value,
    validate_only: bool,
) -> Result<Value> {
    let root = text(&entry["url"]);
    let id = text(&entry["id"]);
    let http = client::client()?;
    let token = p.secret(entry["token"].as_str().context("missing peer key")?)?;
    let data = client::body(
        http.get(client::endpoint(root, "/api/v1/snapshot")?)
            .header("x-workstation-portal", "1")
            .bearer_auth(&token)
            .send()
            .await?,
    )
    .await?;
    let instance = text(&data["instance"]);
    ensure!(
        text(&entry["instance"]).is_empty() || entry["instance"] == instance,
        "instance mismatch"
    );
    let mut rows = Vec::new();
    for row in data["services"].as_array().context("invalid snapshot")? {
        let name = row["name"].as_str().context("missing resource ID")?;
        let allowed: Vec<_> = strings(&row["allowed"])
            .filter(|op| op.parse::<Op>().is_ok_and(Op::is_peer))
            .collect();
        let mut endpoints = json!({});
        for (k, v) in workspaces::fields(&row["endpoints"]) {
            if let Some(value) = v.as_str().filter(|url| !url.contains(['@', '$'])) {
                endpoints[k] = json!(value);
            }
        }
        rows.push(json!({"name":name,"title":name,"state":text(&row["state"]),"kind":text(&row["kind"]),
            "health":text(&row["health"]),"endpoints":endpoints,"allowed":allowed,"actions":[],
            "control":"api","scope":"peer","controls":[],"readonly":!allowed.iter().any(|v|*v!="logs"),
            "tags":[],"ports":[],"urls":[],"links":[],"dependencies":[],"pending_dependencies":[],"stack_start":false}));
    }
    let portal = &data["portal"];
    ensure!(
        portal.is_null() || portal["protocol"] == 1,
        "unsupported peer protocol"
    );
    let guarded = portal["protocol"] == 1
        && strings(&portal["capabilities"]).any(|v| v == "expected_profile");
    let profile = if guarded {
        portal["profile"].as_str().context("missing profile")?
    } else {
        ""
    };
    let capabilities = strings(&portal["capabilities"])
        .filter(|cap| matches!(*cap, "status" | "resource" | "expected_profile"))
        .collect::<Vec<_>>();
    let mut snapshot = json!({"workspace":entry["name"],"profile":profile,"profiles":[],"scopes":[],"tags":{},"services":rows,"remote":true,"instance":instance,
        "version":text(&portal["version"]),"capabilities":capabilities});
    projection::visible(actor, id, &mut snapshot, true)?;
    let action = text(&q["action"]);
    if action == "status" {
        return Ok(snapshot);
    }
    let names = target::names(q)?;
    ensure!(
        q["expected_profile"]
            .as_str()
            .is_none_or(|value| value == profile),
        "profile changed"
    );
    ensure!(
        names.len() == 1 && action.parse::<Op>().is_ok_and(Op::is_peer),
        "operation unsupported by peer"
    );
    ensure!(
        workspaces::items(&snapshot["services"])
            .any(|s| s["name"] == names[0] && strings(&s["allowed"]).any(|v| v == action)),
        "denied"
    );
    let offset = u16::try_from(q["log_offset"].as_u64().unwrap_or_default())?;
    ensure!(offset == 0 || action == "logs", "unexpected log offset");
    let digest = Sha256::digest(serde_json::to_vec(&(root, instance, profile, guarded))?);
    let revision = format!("{digest:x}");
    ensure!(
        q["expected_revision"].is_null() || q["expected_revision"] == revision,
        "peer changed"
    );
    if validate_only {
        return Ok(
            json!({"profile":profile,"revision":revision, "resources":names,"operation":action}),
        );
    }
    let mut payload =
        json!({"resource":names[0],"action":action,"instance":instance,"log_offset":offset});
    if guarded {
        payload["expected_profile"] = json!(profile);
    }
    let resp = http
        .post(client::endpoint(root, "/api/v1/resource")?)
        .bearer_auth(token)
        .json(&payload)
        .timeout(Duration::from_secs(if action == "logs" { 10 } else { 300 }))
        .send()
        .await?;
    let data = client::body(resp).await?;
    if action == "logs" {
        return Ok(
            json!({"output":text(&data["output"]),"has_more":data["has_more"]==true,"boundary":text(&data["boundary"])}),
        );
    }
    ensure!(data["ok"] == true, "peer action failed");
    Ok(json!({"ok":true}))
}
