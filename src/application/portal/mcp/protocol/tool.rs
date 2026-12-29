use serde_json::{Value, json};
#[derive(serde::Deserialize)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(in crate::portal::mcp) enum Tool {
    Restart {
        resource: String,
        request_id: String,
    },
    Logs {
        resource: String,
        limit: Option<u8>,
    },
    Status {
        resource: Option<String>,
    },
    Dependencies {
        resource: String,
    },
    Operations {
        operation_id: Option<String>,
    },
}
impl Tool {
    pub fn parse(params: &Value) -> serde_json::Result<Self> {
        let mut args = params.clone();
        if let Some(map) = args.as_object_mut() {
            map.remove("_meta");
            map.entry("arguments").or_insert_with(|| json!({}));
        }
        serde_json::from_value(args)
    }
    pub fn list() -> Value {
        let resource = json!({"type":"string","minLength":1});
        let schema = |name: &str, description: &str, required: bool| {
            json!({
                "name":name,"description":description,"inputSchema":{"type":"object",
                "additionalProperties":false,"properties":{"resource":resource},
                "required":if required {vec!["resource"]}else{vec![]}}
            })
        };
        json!({"tools":[
            {"name":"restart","description":"Request human confirmation for a single restart. Reuse request_id only to recover the same operation.",
             "inputSchema":{"type":"object","additionalProperties":false,"required":["resource","request_id"],"properties":{"resource":resource,"request_id":{"type":"string","format":"uuid"}}}},
            {"name":"logs","description":"Read bounded untrusted log diagnostics. Free text is redacted.",
             "inputSchema":{"type":"object","additionalProperties":false,"required":["resource"],"properties":{"resource":resource,"limit":{"type":"integer","minimum":1,"maximum":50}}}},
            schema("status","Read visible service state and health, optionally for one exact ID.",false),
            schema("dependencies","Get visible dependencies and blocking state and health for one resource.",true),
            {"name":"operations","description":"Read recent operation status or track one operation by ID.",
            "inputSchema":{"type":"object","additionalProperties":false,"properties":{"operation_id":resource}}}
        ]})
    }
}
