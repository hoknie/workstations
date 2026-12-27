use super::{
    resource::Resource,
    validation::{check_scope, dependencies, id},
};
use crate::{
    ControlMethod, Diagnostic, ResourceKind, RunMode, Workspace, fields, merge, strings, text,
    transfers::selection::Selection,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use strum::VariantArray;
impl Selection {
    pub fn resolve_workspace(
        &self,
        doc: &Value,
        profile: &str,
        mode: RunMode,
    ) -> Result<Workspace> {
        let p = &doc["profiles"][profile];
        ensure!(
            profile.is_empty() || !p.is_null(),
            Diagnostic::unknown_profile(profile)
        );
        let default = p["scope"]
            .as_str()
            .unwrap_or(text(&doc["scopes"]["default"]));
        let mut resources = BTreeMap::new();
        for category in ResourceKind::VARIANTS {
            let kind = category.as_ref();
            for (key, r) in fields(&doc[kind]) {
                let o = &p["overrides"][kind][key];
                let name = id(*category, key);
                let binding = self.profiles.get(profile).and_then(|map| map.get(&name));
                let profile_scope = o["scope"].as_str().unwrap_or(default);
                let scope = binding
                    .as_ref()
                    .and_then(|b| b.scope.as_deref())
                    .unwrap_or(profile_scope);
                check_scope(doc, scope)?;
                let location = &doc["scopes"]["registry"][scope];
                let remote = location["type"] != crate::ScopeType::Local.as_ref();
                let c = &r["control"];
                let available: Vec<_> = ControlMethod::VARIANTS
                    .iter()
                    .map(AsRef::as_ref)
                    .filter(|m| !c[*m].is_null())
                    .collect();
                let profile_method = o["control"]
                    .as_str()
                    .or(c["default"].as_str())
                    .or_else(|| (available.len() == 1).then(|| available[0]));
                let method = binding
                    .as_ref()
                    .and_then(|b| b.control.as_deref())
                    .or(profile_method)
                    .with_context(|| Diagnostic::control_required().at(key))?;
                ensure!(
                    available.contains(&method),
                    Diagnostic::unknown_control(method).at(&name)
                );
                let method = method
                    .parse::<ControlMethod>()
                    .context(Diagnostic::unknown_control(method))?;
                let mut control = json!({});
                if let Some(reference) = c[method.as_ref()]["ref"].as_str() {
                    control = doc["compose"][reference].clone()
                }
                if method == ControlMethod::Command {
                    control["run"] = c[method.as_ref()].clone()
                } else {
                    merge(&mut control, c[method.as_ref()].clone())
                }
                let allowed =
                    |list: &Value, id: &str| list.is_null() || strings(list).any(|s| s == id);
                let enabled = allowed(&control["scopes"], scope)
                    && allowed(&control["when"]["scopes"], scope)
                    && allowed(&control["when"]["modes"], mode.as_ref())
                    && (control["on_dev"] != true
                        || (mode == crate::RunMode::Development && scope == "local"));
                ensure!(
                    remote || enabled,
                    Diagnostic::control_unavailable(method, scope, mode).at(key)
                );
                let readonly = remote
                    || location["read_only"] != false
                    || c["read_only"] == true
                    || c["immutable"] == true
                    || control["read_only"]
                        .as_bool()
                        .or(control["immutable"].as_bool())
                        .or(c["read_only"].as_bool())
                        .or(c["immutable"].as_bool())
                        .unwrap_or(true);

                let deps = dependencies(doc, &r["dependencies"]).with_context(|| name.clone())?;
                let links = dependencies(doc, &r["links"])
                    .with_context(|| format!("{name}.links"))?
                    .into_iter()
                    .map(|d| d.name)
                    .filter(|target| target != &name)
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                resources.insert(
                    name.clone(),
                    Resource {
                        name,
                        binding: binding.cloned(),
                        kind: *category,
                        raw: r.clone(),
                        placement: super::placement::Placement {
                            profile_scope: profile_scope.into(),
                            profile_method: profile_method
                                .map(str::parse)
                                .transpose()
                                .context(Diagnostic::unknown_control(method))?,
                            scope: scope.into(),
                            method,
                            control,
                            remote,
                            readonly,
                        },
                        dependencies: deps,
                        links,
                    },
                );
            }
        }
        let ws = Workspace {
            resources,
            profile: p.clone(),
            scope: default.into(),
        };
        let mut out = Vec::new();
        let mut visiting = BTreeSet::new();
        for name in ws.resources.keys() {
            ws.visit(name, &mut visiting, &mut out, true)?;
        }
        Ok(ws)
    }
}
