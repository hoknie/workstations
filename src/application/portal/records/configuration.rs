use serde_json::{Value, json};
use sha2::{Digest, Sha256};
pub(in crate::portal) fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
pub(in crate::portal) const EDITABLE_FIELDS: [&str; 4] = [
    "organization",
    "intervals",
    "notifications",
    "max_parallel_operations",
];
pub(in crate::portal) fn editable(v: &Value) -> Value {
    let mut out = json!({"version":1});
    for k in EDITABLE_FIELDS {
        if !v[k].is_null() {
            out[k] = v[k].clone()
        }
    }
    out
}
pub(in crate::portal) fn mask(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let name = k.to_ascii_lowercase();
                if [
                    "password",
                    "token",
                    "secret",
                    "key",
                    "credential",
                    "env",
                    "command",
                    "run",
                    "hooks",
                    "url",
                    "script",
                    "vars",
                    "api_key",
                    "arguments",
                ]
                .iter()
                .any(|part| name.contains(part))
                {
                    *v = json!("***")
                } else {
                    mask(v)
                }
            }
        }
        Value::Array(list) => {
            for v in list {
                mask(v)
            }
        }
        Value::String(s) if s.contains("://") && s.contains('@') => *s = "***".to_owned(),
        _ => {}
    }
}
