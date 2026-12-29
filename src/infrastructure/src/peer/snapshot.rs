use crate::environment::ContextEnv;
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use workspaces::Diagnostic;
use workspaces::ResourceKind;
use workspaces::{Health, ResourceState};
use workspaces::{Resource, fields, items, text};

use super::transport::fetch;

#[derive(Default, Clone)]
pub struct PeerSnapshot {
    pub resources: BTreeMap<String, Value>,
    pub errors: BTreeMap<String, Diagnostic>,
}

impl PeerSnapshot {
    pub fn collect(env: &ContextEnv<'_>, names: &[String]) -> Self {
        Self::read(env, names, false)
    }

    pub fn read(env: &ContextEnv<'_>, names: &[String], background: bool) -> Self {
        let mut result = Self::default();
        let mut scopes = BTreeMap::new();
        for name in names {
            let Some(r) = env.ws.resources.get(name).filter(|r| r.placement.remote) else {
                continue;
            };
            let data = scopes.entry(&r.placement.scope).or_insert_with(|| {
                if background {
                    super::transport::states(env, &r.placement.scope)
                } else {
                    fetch(env, &r.placement.scope, None)
                }
            });
            match data {
                Ok(value) => {
                    if let Some(row) = items(&value["services"]).find(|row| {
                        row["name"] == r.name
                            && row["kind"]
                                == if r.kind == ResourceKind::Services {
                                    workspaces::DisplayKind::App.as_ref()
                                } else {
                                    workspaces::DisplayKind::Docker.as_ref()
                                }
                    }) {
                        result.resources.insert(r.name.clone(), row.clone());
                    }
                }
                Err(e) => {
                    result
                        .errors
                        .insert(r.placement.scope.clone(), Diagnostic::from_error(e));
                }
            }
        }
        result
    }

    pub fn status(&self, r: &Resource) -> Result<(ResourceState, Health)> {
        if let Some(reason) = self.errors.get(&r.placement.scope) {
            anyhow::bail!(reason.clone().at(&r.placement.scope))
        }
        let row = self
            .resources
            .get(&r.name)
            .with_context(|| Diagnostic::not_published(&r.name, &r.placement.scope))?;
        let state = match text(&row["state"]).parse() {
            Ok(
                state @ (ResourceState::Running
                | ResourceState::Stopped
                | ResourceState::Absent
                | ResourceState::Exited),
            ) => state,
            _ => ResourceState::Unknown,
        };
        let health = text(&row["health"]).parse().unwrap_or(Health::Unhealthy);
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
