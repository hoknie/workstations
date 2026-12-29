use serde_json::{Value, json};

pub(in crate::portal::mcp) fn prompt(id: &str, workspace: &str, plan: &Value) -> Value {
    let message = format!(
        "Restart {} in workspace {} ({}) for profile {}? Dependencies (start=true permits starting if needed, otherwise check only): {}",
        plan["resource"],
        workspace,
        plan["confirm"],
        plan["expected_profile"],
        plan["mcp_dependencies"]
    );
    json!({
       "jsonrpc":"2.0","id":id,"method":"elicitation/create",
       "params":{"message":message,"requestedSchema":{
           "type":"object","properties":{"approve":{"type":"boolean","title":"Approve this restart"}},
           "required":["approve"]
       }}
    })
}
pub(in crate::portal::mcp) fn approved(response: &Value, id: &str) -> bool {
    response["jsonrpc"] == "2.0"
        && response["id"] == id
        && response.get("method").is_none()
        && response.get("error").is_none()
        && response["result"]["action"] == "accept"
        && response["result"]["content"]["approve"] == true
}
