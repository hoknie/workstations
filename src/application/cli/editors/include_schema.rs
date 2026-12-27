use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(in crate::cli) fn resolve<'a>(base: &'a Value, mut s: &'a Value) -> &'a Value {
    for _ in 0..32 {
        let union = s
            .get("anyOf")
            .or_else(|| s.get("oneOf"))
            .and_then(Value::as_array);
        if s["then"]["$ref"] == "#/definitions/includePath" {
            s = &s["else"];
        } else if let Some(v) = union
            && v.first()
                .is_some_and(|item| item["$ref"] == "#/definitions/includePath")
        {
            s = v.get(1).unwrap_or(&Value::Null);
        } else if let Some(path) = s["$ref"].as_str().and_then(|p| p.strip_prefix('#')) {
            s = base.pointer(path).unwrap_or(&Value::Null);
        } else if s["allOf"].as_array().is_some_and(|a| a.len() == 1)
            && s["allOf"][0]["$ref"].is_string()
            && s["properties"].is_null()
        {
            s = &s["allOf"][0];
        } else {
            if s["type"].is_null()
                && let Some(items) = union
                && let Some(object) = items
                    .iter()
                    .map(|v| resolve(base, v))
                    .find(|v| v["type"] == "object")
            {
                return object;
            }
            return s;
        }
    }
    &Value::Null
}

pub(in crate::cli) fn child<'a>(s: &'a Value, key: &str) -> &'a Value {
    s["properties"]
        .get(key)
        .unwrap_or(&s["additionalProperties"])
}

pub(in crate::cli) fn segment(key: &str) -> String {
    if key.is_empty() {
        return "~".into();
    }
    key.bytes()
        .map(|b| {
            if b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b) {
                (b as char).to_string()
            } else {
                format!("~{b:02x}")
            }
        })
        .collect()
}

fn refs(base: &Value, v: &Value, names: &mut BTreeSet<String>) {
    if let Some(name) = v["$ref"]
        .as_str()
        .and_then(|p| p.strip_prefix("#/definitions/"))
        && names.insert(name.to_owned())
    {
        refs(base, &base["definitions"][name], names);
    }
    match v {
        Value::Object(o) => o.values().for_each(|x| refs(base, x, names)),
        Value::Array(a) => a.iter().for_each(|x| refs(base, x, names)),
        _ => {}
    }
}
pub(in crate::cli) fn standalone(base: &Value, s: &Value) -> Value {
    let mut doc = s.clone();
    doc["$schema"] = base["$schema"].clone();
    if s["properties"]["<<"].is_null() && resolve(base, child(s, "services"))["type"] == "object" {
        doc["properties"]["<<"] =
            json!({"type":"object","maxProperties":0,"additionalProperties":false});
    }
    let mut names = BTreeSet::new();
    refs(base, s, &mut names);
    for name in names {
        doc["definitions"][&name] = base["definitions"][&name].clone();
    }
    doc
}

fn named<'a>(base: &'a Value, name: &str) -> Option<&'a Value> {
    if name == "resource" {
        return base["definitions"].get("resource");
    }
    let mut s = base;
    for part in name.split('.') {
        s = if s["type"] == "array" && part == "items" {
            &s["items"]
        } else if let Some((_, v)) = s["properties"]
            .as_object()
            .and_then(|o| o.iter().find(|(k, _)| segment(k) == part))
        {
            v
        } else {
            &s["additionalProperties"]
        };
        s = resolve(base, s);
        if !s.is_object() {
            return None;
        }
    }
    Some(s)
}

pub(in crate::cli) fn managed(base: &Value, name: &str) -> bool {
    name != "workspace"
        && (name == "resource"
            || name
                .strip_prefix("include-")
                .is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            || base["properties"]
                .get(name.split('.').next().unwrap())
                .is_some())
}

pub(in crate::cli) fn generated(base: &Value, name: &str, raw: &str) -> bool {
    if !managed(base, name) {
        return false;
    }
    let Ok(doc) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    let mut legacy;
    let schema = if let Some(hash) = name.strip_prefix("include-") {
        legacy = doc.clone();
        let Some(obj) = legacy.as_object_mut() else {
            return false;
        };
        obj.remove("$schema");
        obj.remove("definitions");
        if let Some(props) = obj.get_mut("properties").and_then(Value::as_object_mut) {
            props.remove("<<");
            if props.is_empty() {
                obj.remove("properties");
            }
        }
        if &format!("{:x}", Sha256::digest(legacy.to_string()))[..16] != hash {
            return false;
        }
        &legacy
    } else if let Some(s) = named(base, name) {
        s
    } else {
        return false;
    };
    let mut expected = standalone(base, schema);
    if expected == doc {
        return true;
    }
    // Older editor schemas did not yet allow the Compose guard.
    expected["properties"] = schema["properties"].clone();
    if schema.get("properties").is_none() {
        expected.as_object_mut().unwrap().remove("properties");
    }
    expected == doc
}

// Starter files have no merge, so use the constraints for inline controls.
fn inline_rules(s: &Value) -> &Value {
    if s["if"]["not"]["required"][0] == "<<" {
        &s["then"]
    } else {
        s
    }
}

fn required(s: &Value) -> Vec<&str> {
    inline_rules(s)["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}
pub(in crate::cli) fn template(base: &Value, s: &Value) -> Value {
    let s = resolve(base, s);
    if let Some(value) = s
        .get("const")
        .or_else(|| s.get("default"))
        .or_else(|| s["enum"].get(0))
    {
        return value.clone();
    }
    match s["type"].as_str() {
        Some("object") => {
            let mut keys = BTreeSet::new();
            let rules = inline_rules(s);
            for rule in
                std::iter::once(rules).chain(rules["allOf"].as_array().into_iter().flatten())
            {
                keys.extend(required(rule));
                if let Some(options) = rule
                    .get("oneOf")
                    .or_else(|| rule.get("anyOf"))
                    .and_then(Value::as_array)
                    && options.iter().all(|v| v["required"].is_array())
                    && let Some(best) = options.iter().min_by_key(|v| {
                        required(v)
                            .into_iter()
                            .filter(|k| !keys.contains(k))
                            .map(|k| 1 + required(resolve(base, child(s, k))).len())
                            .sum::<usize>()
                    })
                {
                    keys.extend(required(best));
                }
            }
            let mut obj = json!({});
            for k in keys {
                obj[k] = template(base, child(s, k));
            }
            if s == resolve(base, &base["properties"]["scopes"]) {
                obj["default"] = json!("local");
                obj["registry"]["local"] = template(base, &base["definitions"]["scope"]);
                obj["registry"]["local"]["type"] = json!("local");
            }
            obj
        }
        Some("array") => Value::Array(
            (0..s["minItems"].as_u64().unwrap_or(0))
                .map(|_| template(base, &s["items"]))
                .collect(),
        ),
        Some("boolean") => json!(false),
        Some("integer" | "number") => s.get("minimum").cloned().unwrap_or(json!(0)),
        _ => json!(""),
    }
}
