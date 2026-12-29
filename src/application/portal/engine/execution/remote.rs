use super::super::{client, target};

use crate::portal::PortalError;
use crate::portal::{Actor, Portal};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use workspaces::Operation as Op;
use workspaces::{strings, text};

impl Portal {
    /// v1 peers never receive a local dashboard token, workspace path, browser
    /// command or profile selector. A peer grant is always per exact resource.
    pub(super) async fn request_peer(
        &self,
        actor: &Actor,
        entry: &Value,
        q: &Value,
        validate_only: bool,
    ) -> Result<Value> {
        let root = text(&entry["url"]);
        let id = text(&entry["id"]);
        let http = client::client()?;
        let token = self
            .secret(entry["token"].as_str().context("missing peer key")?)
            .await?;
        let layout = q["action"] == Op::Layout.as_ref();
        let data = client::body(
            http.get(client::endpoint(root, "/api/v1/snapshot")?)
                .header("x-workstation-layout", if layout { "1" } else { "0" })
                .header("x-workstation-portal", "1")
                .header(
                    "x-workstation-states",
                    if q["action"] == Op::Status.as_ref() {
                        "1"
                    } else {
                        "0"
                    },
                )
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
            "health":text(&row["health"]),"health_pending":row["health_pending"]==true,"endpoints":endpoints,"allowed":allowed,"actions":[],
            "control":workspaces::ControlMethod::API,"scope":"peer","controls":[],"readonly":!allowed.iter().any(|v|*v!=Op::Logs.as_ref()),
            "tags":[],"ports":[],"urls":[],"links":[],"dependencies":[],"pending_dependencies":[],"stack_start":false}));
        }
        let portal = &data["portal"];
        ensure!(
            portal.is_null() || portal["protocol"] == 1,
            "unsupported peer protocol"
        );
        let guarded = portal["protocol"] == 1
            && strings(&portal["capabilities"])
                .any(|v| v == workspaces::PeerCapability::ExpectedProfile.as_ref());
        let profile = if guarded {
            portal["profile"].as_str().context("missing profile")?
        } else {
            ""
        };
        let capabilities = strings(&portal["capabilities"])
            .filter_map(|cap| cap.parse::<workspaces::PeerCapability>().ok())
            .collect::<Vec<_>>();
        let mut snapshot = json!({"workspace":entry["name"],"profile":profile,"profiles":[],"scopes":[],"tags":{},"services":rows,"remote":true,"instance":instance,
        "version":text(&portal["version"]),"capabilities":capabilities});
        actor.project_workspace(id, &mut snapshot, true)?;
        let action = text(&q["action"])
            .parse::<Op>()
            .map_err(|_| anyhow::anyhow!("unsupported workspace operation"))?;
        if matches!(action, Op::Status | Op::Layout) {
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
            names.len() == 1 && action.is_peer(),
            "operation unsupported by peer"
        );
        ensure!(
            workspaces::items(&snapshot["services"])
                .any(|s| s["name"] == names[0]
                    && strings(&s["allowed"]).any(|v| v == action.as_ref())),
            PortalError::Denied
        );
        let offset = u16::try_from(q["log_offset"].as_u64().unwrap_or_default())?;
        ensure!(offset == 0 || action == Op::Logs, "unexpected log offset");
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
            .timeout(Duration::from_secs(if action == Op::Logs {
                10
            } else {
                300
            }))
            .send()
            .await
            .context(portal_domain::OperationFailure::OutcomeUnknown)?;
        let data = client::body(resp)
            .await
            .context(portal_domain::OperationFailure::OutcomeUnknown)?;
        if action == Op::Logs {
            return Ok(
                json!({"output":text(&data["output"]),"has_more":data["has_more"]==true,"boundary":text(&data["boundary"])}),
            );
        }
        ensure!(data["ok"] == true, "peer action failed");
        Ok(json!({"ok":true}))
    }
}
