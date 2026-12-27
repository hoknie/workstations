use super::super::target::allowed;
use crate::portal::Actor;

use anyhow::{Result, ensure};
use authorization::Action;
use authorization::AuthorizationTarget;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use workspaces::Operation as Op;
use workspaces::{items, strings, text};

impl Actor {
    pub(in crate::portal::engine) fn project_workspace(
        &self,
        workspace: &str,
        data: &mut Value,
        legacy: bool,
    ) -> Result<()> {
        let profile = text(&data["profile"]).to_owned();
        let can = |resource: &str, op: &str| {
            if legacy && profile.is_empty() {
                self.allowed_unprofiled(workspace, resource, Action::View.as_ref())
                    && self.allowed_unprofiled(workspace, resource, op)
            } else {
                allowed(
                    self,
                    AuthorizationTarget {
                        workspace,
                        profile: &profile,
                        resource,
                    },
                    op,
                )
            }
        };
        let visible = |row: &Value| can(text(&row["name"]), Action::View.as_ref());
        ensure!(data["resources"].is_null(), "invalid status");
        let rows = data["services"]
            .as_array_mut()
            .ok_or_else(|| anyhow::anyhow!("missing status"))?;
        rows.retain(visible);
        ensure!(
            !rows.is_empty() || can("", Action::View.as_ref()),
            "access denied"
        );
        let ids: BTreeSet<_> = rows.iter().map(|s| text(&s["name"]).to_owned()).collect();
        for row in rows {
            let id = text(&row["name"]).to_owned();
            ensure!(!id.is_empty(), "invalid service");
            row["id"] = json!(id);
            for field in ["dependencies", "links", "pending_dependencies"] {
                if let Some(edges) = row[field].as_array_mut() {
                    edges.retain(|name| ids.contains(text(name)));
                }
            }
            let mut actions: Vec<String> = strings(&row["allowed"])
                .filter_map(|op| {
                    let op = if op == Op::Up.as_ref() {
                        Action::Start.as_ref()
                    } else {
                        op
                    };
                    (op.parse::<Op>().is_ok_and(Op::is_peer) && can(&id, op)).then(|| op.to_owned())
                })
                .collect();
            if actions.iter().any(|op| op == Action::Start.as_ref()) {
                actions.push(Op::Up.as_ref().into());
            }
            if !legacy && row["state"] != workspaces::ResourceState::Preview.as_ref() {
                for op in [
                    Action::Bind,
                    Action::Runtime,
                    Action::Variables,
                    Action::Reveal,
                    Action::ForceStop,
                ] {
                    if can(&id, op.as_ref())
                        && (op != Action::Reveal
                            || (self.recent() && can(&id, Action::Variables.as_ref())))
                        && (op != Action::ForceStop
                            || (row["control"] != workspaces::ControlMethod::API
                                && actions.iter().any(|o| o == Action::Stop.as_ref())))
                        && (row["control"] != workspaces::ControlMethod::API || op == Action::Bind)
                    {
                        actions.push(op.as_ref().into());
                    }
                }
            }
            row["allowed"] = json!(actions);
            if let Some(tasks) = row["actions"].as_array_mut() {
                tasks.retain(|item| {
                    can(&id, &format!("action:{}", text(&item["id"])))
                        && item["operation"].as_str().is_none_or(|op| can(&id, op))
                });
            }
            if !can(&id, Action::Variables.as_ref()) {
                row[Action::Variables.as_ref()] = json!({});
            }
            if !can(&id, Action::Runtime.as_ref()) {
                row["connection"] = Value::Null;
                row["launch"] = Value::Null;
            }
            // Exceptions can contain ungranted dependency names or private paths.
            row["detail"] = if row["diagnostic"].is_null() {
                Value::Null
            } else {
                json!({"code":"execution_failed","params":{}})
            };
            row.as_object_mut().unwrap().remove("diagnostic");
        }
        let top = [
            Action::Profile,
            Action::Switch,
            Action::Placement,
            Action::Start,
            Action::Stop,
            Action::Restart,
        ]
        .into_iter()
        .filter(|op| !legacy && can("", op.as_ref()))
        .collect::<Vec<_>>();
        if let Some(profiles) = data["profiles"].as_array_mut() {
            profiles.retain(|p| self.allowed(workspace, text(&p["id"]), "", Action::View));
        }
        data["allowed"] = json!(top);
        data["protocol"] = json!(if legacy { 1 } else { 2 });
        Ok(())
    }

    pub(in crate::portal::engine) fn limit_output(
        &self,
        id: &str,
        command: &Value,
        mut response: Value,
    ) -> Value {
        let profile = text(&command["profile"]);
        if let Some(summary) = response["summary"].as_array_mut() {
            summary.retain(|row| {
                allowed(
                    self,
                    AuthorizationTarget {
                        workspace: id,
                        profile,
                        resource: text(&row["resource"]),
                    },
                    Action::View.as_ref(),
                )
            });
            for row in summary {
                if !allowed(
                    self,
                    AuthorizationTarget {
                        workspace: id,
                        profile,
                        resource: text(&row["resource"]),
                    },
                    Action::Output.as_ref(),
                ) && let Some(map) = row.as_object_mut()
                {
                    map.remove(Action::Output.as_ref());
                }
            }
            response
                .as_object_mut()
                .unwrap()
                .remove(Action::Output.as_ref());
        }
        if response[Action::Output.as_ref()].is_string()
            && !items(&command["resources"]).all(|resource| {
                allowed(
                    self,
                    AuthorizationTarget {
                        workspace: id,
                        profile,
                        resource: text(resource),
                    },
                    Action::Output.as_ref(),
                )
            })
        {
            return json!({"ok":true});
        } else if let Some(output) = response[Action::Output.as_ref()].as_str() {
            response[Action::Output.as_ref()] =
                json!(output.chars().take(24000).collect::<String>());
        }
        response
    }
}
