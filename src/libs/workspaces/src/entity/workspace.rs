use super::resource::{Dependency, Resource};
use crate::Diagnostic;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub fn merge(base: &mut Value, patch: Value) {
    if let (Value::Object(map), Value::Object(items)) = (&mut *base, &patch) {
        for (key, value) in items {
            merge(map.entry(key).or_insert(Value::Null), value.clone())
        }
    } else {
        *base = patch
    }
}

pub fn fields(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}
pub fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
pub fn strings(v: &Value) -> impl Iterator<Item = &str> {
    items(v).filter_map(Value::as_str)
}
pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

const KINDS: [&str; 2] = ["services", "infrastructure"];
const METHODS: [&str; 3] = ["local", "compose", "command"];
fn id(kind: &str, key: &str) -> String {
    if kind == "services" {
        key.to_owned()
    } else {
        format!("i:{key}")
    }
}

pub struct Workspace {
    pub resources: BTreeMap<String, Resource>,
    pub profile: Value,
    pub scope: String,
}
fn dependencies(doc: &Value, raw: &Value) -> Result<Vec<Dependency>> {
    let mut result = Vec::new();
    for dep in items(&raw["dependencies"]) {
        let (kind, selector, tag) = if let Some(s) = dep.as_str() {
            let (prefix, key) = s.split_once(':').unwrap_or(("s", s));
            let tag = key.strip_prefix("tag:").or_else(|| key.strip_prefix('#'));
            (
                if matches!(prefix, "i" | "infra") {
                    "infrastructure"
                } else {
                    "services"
                },
                tag.unwrap_or(key),
                tag.is_some(),
            )
        } else if let Some(key) = dep["infrastructure"].as_str() {
            ("infrastructure", key, false)
        } else if let Some(tag) = dep["tag"].as_str() {
            (text(&dep["kind"]), tag, true)
        } else {
            ("services", text(&dep["service"]), false)
        };
        let optional = dep["optional"] == true;
        let mut found = false;
        for (key, r) in fields(&doc[kind]) {
            if if tag {
                strings(&r["tags"]).any(|t| t == selector)
            } else {
                key == selector
            } {
                found = true;
                result.push(Dependency {
                    name: id(kind, key),
                    condition: text(&dep["condition"]).into(),
                    optional,
                    when_env: fields(&dep["when_env"])
                        .map(|(key, v)| (key.clone(), text(v).into()))
                        .collect(),
                });
            }
        }
        ensure!(
            found || optional,
            Diagnostic::unresolved_dependency(format!("{kind}/{selector}"))
        );
    }
    Ok(result)
}

fn check_scope(doc: &Value, scope: &str) -> Result<()> {
    ensure!(
        !doc["scopes"]["registry"][scope].is_null(),
        Diagnostic::unknown_scope(scope)
    );
    Ok(())
}

pub fn validate(doc: &Value) -> Result<()> {
    for (_, grants) in fields(&doc["server"]["tokens"]) {
        for (name, _) in fields(grants) {
            let (kind, key) = name
                .strip_prefix("i:")
                .map_or(("services", name.as_str()), |id| ("infrastructure", id));
            ensure!(
                doc[kind].get(key).is_some(),
                "unknown server token resource {name}"
            );
        }
    }
    check_scope(doc, text(&doc["scopes"]["default"]))?;
    if let Some(id) = doc["default_profile"].as_str() {
        ensure!(
            !doc["profiles"][id].is_null(),
            "unknown default_profile {id}"
        );
    }
    for (_, project) in fields(&doc["compose"]) {
        check_connection(doc, project)?
    }
    for (name, p) in fields(&doc["profiles"]) {
        check_scope(doc, text(&p["scope"]))?;
        for kind in KINDS {
            for (key, o) in fields(&p["overrides"][kind]) {
                let c = &doc[kind][key]["control"];
                ensure!(!c.is_null(), "profile {name}: unknown {kind}/{key}");
                if let Some(s) = o["scope"].as_str() {
                    check_scope(doc, s)?
                }
                if let Some(m) = o["control"].as_str() {
                    ensure!(!c[m].is_null(), "profile {name}: missing {key}/{m}")
                }
            }
        }
    }
    for kind in KINDS {
        for (key, r) in fields(&doc[kind]) {
            let c = &r["control"];
            for m in METHODS {
                let v = &c[m];
                if let Some(reference) = v["ref"].as_str() {
                    ensure!(
                        !doc["compose"][reference].is_null(),
                        "{key}: unknown compose ref {reference}"
                    );
                }
                check_connection(doc, v)?;
                for scope in strings(&v["scopes"]).chain(strings(&v["when"]["scopes"])) {
                    check_scope(doc, scope)?
                }
                if m == "local" && v["wait_healthy"] == true {
                    ensure!(
                        !r["healthcheck"].is_null() && r["healthcheck"]["compose"] != true,
                        "{key}: wait_healthy requires a local healthcheck"
                    );
                }
                for task in items(&v["hooks"]["before_start"]) {
                    ensure!(
                        m != "compose" || task["target"] == "host",
                        "{key}: before_start requires target host"
                    );
                }
                for task in fields(&v["actions"])
                    .map(|(_, v)| v)
                    .chain(fields(&v["hooks"]).flat_map(|(_, v)| items(v)))
                {
                    if m == "compose" && task["command"].is_string() && task["target"] != "host" {
                        let mut services = strings(&v["services"]);
                        ensure!(
                            match task["service"].as_str() {
                                Some(s) => services.any(|x| x == s),
                                None => services.count() == 1,
                            },
                            "{key}: specify a valid container service"
                        );
                    }
                }
            }
        }
    }

    Ok(())
}
fn check_connection(doc: &Value, v: &Value) -> Result<()> {
    if let Some(name) = v["connection"].as_str() {
        ensure!(
            !doc["connections"][name].is_null(),
            Diagnostic::unknown_connection(name)
        )
    }
    Ok(())
}

impl Workspace {
    pub fn resolve(doc: &Value, profile: &str, mode: &str) -> Result<Self> {
        Self::selected(doc, profile, mode, &Default::default())
    }
    pub fn selected(
        doc: &Value,
        profile: &str,
        mode: &str,
        selection: &crate::dto::selection::Selection,
    ) -> Result<Self> {
        let p = &doc["profiles"][profile];
        ensure!(
            profile.is_empty() || !p.is_null(),
            Diagnostic::unknown_profile(profile)
        );
        let default = p["scope"]
            .as_str()
            .unwrap_or(text(&doc["scopes"]["default"]));
        let mut resources = BTreeMap::new();
        for kind in KINDS {
            for (key, r) in fields(&doc[kind]) {
                let o = &p["overrides"][kind][key];
                let name = id(kind, key);
                let binding = selection
                    .profiles
                    .get(profile)
                    .and_then(|map| map.get(&name));
                let profile_scope = o["scope"].as_str().unwrap_or(default);
                let scope = binding
                    .as_ref()
                    .and_then(|b| b.scope.as_deref())
                    .unwrap_or(profile_scope);
                check_scope(doc, scope)?;
                let location = &doc["scopes"]["registry"][scope];
                let remote = location["type"] != "local";
                let c = &r["control"];
                let available: Vec<_> = METHODS.into_iter().filter(|m| !c[*m].is_null()).collect();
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
                let mut control = json!({});
                if let Some(reference) = c[method]["ref"].as_str() {
                    control = doc["compose"][reference].clone()
                }
                if method == "command" {
                    control["run"] = c[method].clone()
                } else {
                    merge(&mut control, c[method].clone())
                }
                let allowed =
                    |list: &Value, id: &str| list.is_null() || strings(list).any(|s| s == id);
                let enabled = allowed(&control["scopes"], scope)
                    && allowed(&control["when"]["scopes"], scope)
                    && allowed(&control["when"]["modes"], mode)
                    && (control["on_dev"] != true || (mode == "development" && scope == "local"));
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

                let deps = dependencies(doc, r).with_context(|| name.clone())?;
                resources.insert(
                    name.clone(),
                    Resource {
                        name,
                        binding: binding.cloned(),
                        kind: kind.into(),
                        raw: r.clone(),
                        profile_scope: profile_scope.into(),
                        profile_method: profile_method.map(String::from),
                        scope: scope.into(),
                        method: method.into(),
                        control,
                        remote,
                        readonly,
                        dependencies: deps,
                    },
                );
            }
        }
        let ws = Self {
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
    pub fn get(&self, name: &str) -> Result<&Resource> {
        self.resources
            .get(name)
            .or_else(|| self.resources.get(&format!("i:{name}")))
            .with_context(|| Diagnostic::unknown_resource(name))
    }
    pub fn required(&self, roots: &[String]) -> Result<BTreeSet<String>> {
        let mut required: BTreeSet<_> = roots.iter().cloned().collect();
        for name in self.order(roots)?.into_iter().rev() {
            let r = self.get(&name)?;
            if required.contains(&name) && !r.readonly {
                required.extend(
                    r.dependencies
                        .iter()
                        .filter(|d| !d.optional)
                        .map(|d| d.name.clone()),
                );
            }
        }
        Ok(required)
    }
    pub fn order(&self, roots: &[String]) -> Result<Vec<String>> {
        let mut out = vec![];
        let mut visiting = BTreeSet::new();
        for name in roots {
            self.visit(name, &mut visiting, &mut out, false)?
        }
        Ok(out)
    }
    fn visit(
        &self,
        name: &str,
        visiting: &mut BTreeSet<String>,
        out: &mut Vec<String>,
        validate_all: bool,
    ) -> Result<()> {
        let r = self.get(name)?;
        if out.contains(&r.name) {
            return Ok(());
        }
        if !visiting.insert(r.name.clone()) {
            bail!(Diagnostic::dependency_cycle(name))
        }
        if validate_all || (!r.remote && !r.readonly) {
            for dep in &r.dependencies {
                self.visit(&dep.name, visiting, out, validate_all)?
            }
        }
        visiting.remove(&r.name);
        out.push(r.name.clone());
        Ok(())
    }
}
