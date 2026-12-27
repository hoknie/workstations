use serde_json::Value;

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
