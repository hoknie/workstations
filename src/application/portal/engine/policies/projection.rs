use super::target::{after_view, allowed};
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
        let unprofiled = legacy && profile.is_empty();
        let check = |resource: &str, op: &str| {
            if unprofiled {
                self.allowed_unprofiled(workspace, resource, op)
            } else {
                self.allowed(workspace, &profile, resource, op)
            }
        };
        let view = Action::View.as_ref();
        let visible = |row: &Value| check(text(&row["name"]), view);
        ensure!(data["resources"].is_null(), "invalid status");
        let rows = data["services"]
            .as_array_mut()
            .ok_or_else(|| anyhow::anyhow!("missing status"))?;
        rows.retain(visible);
        let workspace_visible = (!legacy || rows.is_empty()) && check("", view);
        ensure!(!rows.is_empty() || workspace_visible, "access denied");
        let ids: BTreeSet<_> = rows.iter().map(|s| text(&s["name"]).to_owned()).collect();
        for row in rows {
            let id = text(&row["name"]).to_owned();
            ensure!(!id.is_empty(), "invalid service");
            // retain() already checked this row under the same immutable grants.
            let can = |op: &str| {
                if unprofiled {
                    op == view || check(&id, op)
                } else {
                    after_view(op, |permission| check(&id, permission))
                }
            };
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
                    (op.parse::<Op>().is_ok_and(Op::is_peer) && can(op)).then(|| op.to_owned())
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
                    if can(op.as_ref())
                        && (op != Action::Reveal
                            || (self.recent() && can(Action::Variables.as_ref())))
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
                    can(&format!("action:{}", text(&item["id"])))
                        && item["operation"].as_str().is_none_or(can)
                });
            }
            if !can(Action::Variables.as_ref()) {
                row[Action::Variables.as_ref()] = json!({});
            }
            if !can(Action::Runtime.as_ref()) {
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
        .filter(|op| !legacy && workspace_visible && check("", op.as_ref()))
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
            summary.retain_mut(|row| {
                let resource = text(&row["resource"]);
                if !self.allowed(id, profile, resource, Action::View) {
                    return false;
                }
                if !self.allowed(id, profile, resource, Action::Output)
                    && let Some(map) = row.as_object_mut()
                {
                    map.remove(Action::Output.as_ref());
                }
                true
            });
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
