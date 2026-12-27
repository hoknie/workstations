use serde_json::Value;
pub(super) fn project(mut data: Value, action: workspaces::Operation) -> Value {
    use workspaces::Operation as Op;
    if let Some(rows) = data.get_mut("services").and_then(|v| v.as_array_mut()) {
        for row in rows {
            if let Some(object) = row.as_object_mut()
                && let Some(detail) = object.remove("diagnostic")
            {
                object.insert("detail".into(), detail);
            }
        }
    }
    if let Some(summary) = data.get_mut("summary").and_then(|v| v.as_array_mut()) {
        // Bound command output in summaries.
        let mut remaining = 24000usize;
        for entry in summary.iter_mut().rev() {
            if let Some(raw) = entry["output"].as_str() {
                let start = raw
                    .char_indices()
                    .rev()
                    .nth(remaining)
                    .map_or(0, |(i, c)| i + c.len_utf8());
                remaining = remaining.saturating_sub(raw[start..].chars().count());
                entry["output"] = Value::String(raw[start..].into());
            }
        }
        data.as_object_mut().unwrap().remove("output");
    }
    if action != Op::Logs
        && let Some(s) = data["output"].as_str()
    {
        let start = s.char_indices().rev().nth(23999).map_or(0, |(i, _)| i);
        data["output"] = Value::String(s[start..].into());
    }
    data
}
