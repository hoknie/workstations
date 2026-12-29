use serde_json::{Value, json};

pub(in crate::portal::mcp) fn error(code: i32, message: &str) -> Value {
    json!({"code":code,"message":message})
}

pub(in crate::portal::mcp) fn reply(id: Value, result: Result<Value, Value>) -> Value {
    match result {
        Ok(data) => json!({"jsonrpc":"2.0","id":id,"result":data}),
        Err(error) => json!({"jsonrpc":"2.0","id":id,"error":error}),
    }
}

pub(in crate::portal::mcp) fn initialize() -> Value {
    json!({
       "protocolVersion":"2025-06-18",
       "capabilities":{"tools":{}},
       "serverInfo":{"name":"workstation","version":env!("CARGO_PKG_VERSION")}
    })
}

pub(in crate::portal::mcp) fn tool_result(result: anyhow::Result<Value>) -> Value {
    let failed = result.is_err();
    let body = result
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "Unavailable, denied or invalid request".into());
    json!({"isError":failed,"content":[{"type":"text","text":body}]})
}
