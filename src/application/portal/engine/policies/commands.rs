use super::super::target::{allowed, names};
use crate::portal::Actor;

use anyhow::{Context, Result, ensure};
use authorization::AuthorizationTarget;
use serde_json::{Value, json};
use workspaces::Operation as Op;
use workspaces::{items, text};

impl Actor {
    /// Build the agent request only from approved fields. Never forward an inbound
    /// authorization list, file path, raw dashboard operation or environment override.
    pub(in crate::portal::engine) fn authorize_command(
        &self,
        workspace: &str,
        request: &Value,
        meta: &Value,
    ) -> Result<Value> {
        let profile = meta["profile"].as_str().context("missing active profile")?;
        let action = text(&request["action"])
            .parse::<Op>()
            .map_err(|_| anyhow::anyhow!("unsupported workspace operation"))?;
        let mut targets = names(request)?;
        ensure!(
            meta["preview"] != true || action == Op::Placement,
            "preview is read-only"
        );
        let all: Vec<&str> = items(&meta["services"]).map(|r| text(&r["name"])).collect();
        let check = |p: &str, id: &str, op: &str| {
            allowed(
                self,
                AuthorizationTarget {
                    workspace,
                    profile: p,
                    resource: id,
                },
                op,
            )
        };
        ensure!(
            request["expected_profile"]
                .as_str()
                .is_none_or(|p| p == profile),
            portal_domain::OperationFailure::ConfigurationChanged
        );
        ensure!(
            request["expected_revision"].is_null()
                || request["expected_revision"] == meta["revision"],
            portal_domain::OperationFailure::ConfigurationChanged
        );
        let task = request["task"].as_str();
        let right = match action {
            Op::Action => format!(
                "action:{}",
                task.filter(|t| !t.is_empty()).context("missing action")?
            ),
            Op::Variables if task.is_some() => {
                ensure!(
                    self.recent()
                        && check(
                            profile,
                            &targets[0],
                            authorization::Action::Variables.as_ref()
                        ),
                    portal_domain::OperationFailure::AccessDenied
                );
                authorization::Action::Reveal.as_ref().to_owned()
            }
            _ => action.to_string(),
        };
        let next = if matches!(action, Op::Profile | Op::Switch | Op::Placement) {
            let wanted = request["next_profile"]
                .as_str()
                .or_else(|| request["profile"].as_str())
                .context("missing profile")?;
            if wanted.is_empty() {
                text(&meta["default_profile"])
            } else {
                wanted
            }
        } else {
            profile
        };
        let stack = targets.is_empty() && action.is_stack();
        ensure!(
            next.is_empty() || items(&meta["profiles"]).any(|p| p == next),
            "unknown profile"
        );
        ensure!(
            action != Op::Switch || next != profile,
            "profile already active"
        );
        if targets.is_empty() {
            ensure!(
                check(profile, "", &right) && check(next, "", &right),
                portal_domain::OperationFailure::AccessDenied
            );
            if stack {
                for row in items(&meta["services"]) {
                    let name = text(&row["name"]);
                    if row["stack"] == true
                        && (action == Op::Stop || row["autostart"] != false)
                        && items(&row["allowed"]).any(|op| op == action.as_ref())
                    {
                        targets.push(name.into());
                    }
                }
                ensure!(!targets.is_empty(), "no eligible resources");
            }
            if action == Op::Profile {
                ensure!(
                    all.iter().all(|id| check(
                        profile,
                        id,
                        authorization::Action::Profile.as_ref()
                    ) && check(
                        next,
                        id,
                        authorization::Action::Profile.as_ref()
                    )),
                    portal_domain::OperationFailure::AccessDenied
                );
            }
            if action == Op::Switch {
                for id in &all {
                    ensure!(
                        check(profile, id, authorization::Action::Stop.as_ref())
                            && check(next, id, authorization::Action::Start.as_ref())
                            && check(profile, id, authorization::Action::Switch.as_ref())
                            && check(next, id, authorization::Action::Switch.as_ref()),
                        portal_domain::OperationFailure::AccessDenied
                    );
                }
            }
        }
        let mut operation = action;
        for id in &targets {
            ensure!(
                all.contains(&id.as_str()) && check(profile, id, &right),
                portal_domain::OperationFailure::AccessDenied
            );
            let row = items(&meta["services"])
                .find(|r| r["name"] == *id)
                .context("missing target")?;
            if row["remote"] == true {
                ensure!(
                    targets.len() == 1
                        && matches!(
                            action,
                            Op::Logs | Op::Start | Op::Stop | Op::Restart | Op::Bind
                        ),
                    "unsupported peer operation"
                );
            }
            if matches!(
                action,
                Op::Logs | Op::Start | Op::Stop | Op::Restart | Op::ForceStop
            ) {
                let op = action.permission();
                ensure!(
                    items(&row["allowed"]).any(|v| v == op.as_ref()),
                    "operation denied by workspace"
                );
            }
            if let (Op::Action, Some(task)) = (action, task) {
                let named = items(&row["tasks"])
                    .find(|item| item["id"] == task)
                    .context("action denied by workspace")?;
                if let Some(op) = named["operation"].as_str() {
                    ensure!(
                        check(profile, id, op),
                        portal_domain::OperationFailure::AccessDenied
                    );
                    operation = op.parse().context("unsupported task operation")?;
                }
            }
        }
        let startable: Vec<_> = all
            .into_iter()
            .filter(|id| check(profile, id, authorization::Action::Start.as_ref()))
            .collect();
        let binding = if action == Op::Bind {
            if request["binding"].is_object() {
                request["binding"].clone()
            } else {
                json!({"scope":request["scope"],"control":request["control"]})
            }
        } else {
            Value::Null
        };
        let offset = match request["log_offset"].as_u64() {
            Some(n) => u16::try_from(n)?,
            None => 0,
        };
        ensure!(offset == 0 || action == Op::Logs, "unexpected log offset");
        ensure!(
            task.is_none() || matches!(action, Op::Action | Op::Variables),
            "unexpected task"
        );
        Ok(json!({
            "action":action, "operation":operation, "resources":targets, "profile":profile,"next_profile":next,
            "startable":startable, "task":task, "binding":binding, "log_offset":offset,
            "no_deps":request["no_deps"]==true, "stack":stack,
            "revision":meta["revision"]
        }))
    }
}
