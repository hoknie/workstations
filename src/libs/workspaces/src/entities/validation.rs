use super::resource::Dependency;
use crate::Diagnostic;
use anyhow::{Result, ensure};
use serde_json::Value;

use super::values::{fields, items, strings, text};

use crate::{ControlMethod, ResourceKind};
use strum::VariantArray;
pub(super) fn id(kind: ResourceKind, key: &str) -> String {
    if kind == ResourceKind::Services {
        key.to_owned()
    } else {
        format!("i:{key}")
    }
}

pub(super) fn dependencies(doc: &Value, raw: &Value) -> Result<Vec<Dependency>> {
    let mut result = Vec::new();
    for dep in items(raw) {
        let (kind, selector, tag) = if let Some(s) = dep.as_str() {
            let (prefix, key) = s.split_once(':').unwrap_or(("s", s));
            let tag = key.strip_prefix("tag:").or_else(|| key.strip_prefix('#'));
            (
                if matches!(prefix, "i" | "infra") {
                    ResourceKind::Infrastructure
                } else {
                    ResourceKind::Services
                },
                tag.unwrap_or(key),
                tag.is_some(),
            )
        } else if let Some(key) = dep["infrastructure"].as_str() {
            (ResourceKind::Infrastructure, key, false)
        } else if let Some(tag) = dep["tag"].as_str() {
            (
                text(&dep["kind"])
                    .parse()
                    .map_err(|_| Diagnostic::invalid_request())?,
                tag,
                true,
            )
        } else {
            (ResourceKind::Services, text(&dep["service"]), false)
        };
        let optional = dep["optional"] == true;
        let mut found = false;
        for (key, r) in fields(&doc[kind.as_ref()]) {
            if if tag {
                strings(&r["tags"]).any(|t| t == selector)
            } else {
                key == selector
            } {
                found = true;
                result.push(Dependency {
                    name: id(kind, key),
                    condition: text(&dep["condition"])
                        .parse()
                        .map_err(|_| Diagnostic::invalid_request())?,
                    optional,
                    when_env: fields(&dep["when_env"])
                        .map(|(key, v)| (key.clone(), text(v).into()))
                        .collect(),
                });
            }
        }
        ensure!(
            found || optional,
            Diagnostic::unresolved_dependency(format!("{}/{selector}", kind.as_ref()))
        );
    }
    Ok(result)
}

pub(super) fn check_scope(doc: &Value, scope: &str) -> Result<()> {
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
                .map_or((ResourceKind::Services, name.as_str()), |id| {
                    (ResourceKind::Infrastructure, id)
                });
            ensure!(
                doc[kind.as_ref()].get(key).is_some(),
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
        for category in ResourceKind::VARIANTS {
            let kind = category.as_ref();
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
    for category in ResourceKind::VARIANTS {
        let kind = category.as_ref();
        for (key, r) in fields(&doc[kind]) {
            let c = &r["control"];
            for &method in ControlMethod::VARIANTS {
                let m = method.as_ref();
                let v = &c[m];
                if let Some(reference) = v["ref"].as_str() {
                    ensure!(
                        !doc["compose"][reference].is_null(),
                        "{key}: unknown compose ref {reference}"
                    );
                }
                check_connection(doc, v)?;
                if v["provision_postgres"].is_object() {
                    ensure!(
                        *category == ResourceKind::Infrastructure
                            && key == "postgres"
                            && v["wait_healthy"] == true
                            && v["permissions"]["exec"] != false
                            && strings(&v["services"]).count() == 1
                            && r["endpoints"]["local"]["url"].is_string(),
                        "{key}: provision_postgres requires i:postgres with one Compose service, wait_healthy, exec and endpoints.local.url"
                    );
                }
                for scope in strings(&v["scopes"]).chain(strings(&v["when"]["scopes"])) {
                    check_scope(doc, scope)?
                }
                if method == ControlMethod::Local && v["wait_healthy"] == true {
                    ensure!(
                        !r["healthcheck"].is_null() && r["healthcheck"]["compose"] != true,
                        "{key}: wait_healthy requires a local healthcheck"
                    );
                }
                for task in items(&v["hooks"]["before_start"]) {
                    ensure!(
                        method != ControlMethod::Compose
                            || task["target"] == crate::TaskTarget::Host.as_ref(),
                        "{key}: before_start requires target host"
                    );
                }
                for task in fields(&v["actions"])
                    .map(|(_, v)| v)
                    .chain(fields(&v["hooks"]).flat_map(|(_, v)| items(v)))
                {
                    if method == ControlMethod::Compose
                        && task["command"].is_string()
                        && task["target"] != crate::TaskTarget::Host.as_ref()
                    {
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

pub(super) fn check_connection(doc: &Value, v: &Value) -> Result<()> {
    if let Some(name) = v["connection"].as_str() {
        ensure!(
            !doc["connections"][name].is_null(),
            Diagnostic::unknown_connection(name)
        )
    }
    Ok(())
}
