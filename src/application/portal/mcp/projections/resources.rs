use anyhow::{Context, Result};
use serde_json::{Value, json};
use workspaces::{items, strings, text};

fn summary(row: &Value) -> Value {
    json!({"resource":row["name"],"state":row["state"],"health":row["health"],"diagnostic":row["detail"]["code"]})
}
fn find<'a>(data: &'a Value, id: &str) -> Result<&'a Value> {
    items(&data["services"])
        .find(|r| text(&r["name"]) == id)
        .context("unavailable")
}
pub(in crate::portal::mcp) fn status(
    id: &Value,
    data: &Value,
    resource: Option<String>,
) -> Result<Value> {
    let services = match resource {
        Some(name) => vec![summary(find(data, &name)?)],
        None => items(&data["services"]).map(summary).collect(),
    };
    Ok(json!({"workspace":id,"profile":data["profile"],"services":services}))
}
pub(in crate::portal::mcp) fn dependencies(data: &Value, resource: &str) -> Result<Value> {
    let row = find(data, resource)?;
    let blockers = strings(&row["pending_dependencies"])
        .map(|id| find(data, id).map(summary))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"resource":resource,"dependencies":row["dependencies"],"blockers":blockers}))
}
pub(in crate::portal::mcp) fn operation(row: &Value) -> Value {
    json!({"id":row["id"],"action":row["action"],"status":row["status"],"progress":row["progress"],"resources":row["resources"]})
}
