use super::connection::frame;
use crate::portal::mcp::{
    cases::Workspace,
    protocol::{self, Tool, error},
};
use anyhow::{Result, ensure};
use serde_json::Value;
use std::time::Duration;
use tokio::{
    io::{AsyncWriteExt, BufReader},
    net::UnixStream,
    time::timeout,
};
use uuid::Uuid;
use workspaces::text;

pub(super) struct Session {
    io: BufReader<UnixStream>,
    initialized: bool,
    ready: bool,
    elicitation: bool,
}
impl Session {
    pub(super) fn new(io: BufReader<UnixStream>) -> Self {
        Self {
            io,
            initialized: false,
            ready: false,
            elicitation: false,
        }
    }
    async fn send(&mut self, value: Value) -> Result<()> {
        let mut bytes = serde_json::to_vec(&value)?;
        bytes.push(b'\n');
        self.io.get_mut().write_all(&bytes).await?;
        Ok(())
    }
    pub(super) async fn run(mut self, workspace: Workspace) -> Result<()> {
        loop {
            let bytes = frame(&mut self.io).await?;
            if bytes.is_empty() {
                return Ok(());
            }
            let mut id = Value::Null;
            let result = match serde_json::from_slice::<Value>(&bytes) {
                Err(_) => Err(error(-32700, "Parse error")),
                Ok(v) if v["jsonrpc"] != "2.0" || !v["method"].is_string() => {
                    Err(error(-32600, "Invalid request"))
                }
                Ok(v) if v.get("id").is_none() => {
                    if v["method"] == "notifications/initialized" && self.initialized {
                        self.ready = true
                    }
                    continue;
                }
                Ok(v) if v["id"].is_string() || v["id"].is_i64() => {
                    id = v["id"].clone();
                    self.request(&workspace, text(&v["method"]), &v["params"])
                        .await
                }
                _ => Err(error(-32600, "Invalid request")),
            };
            self.send(protocol::reply(id, result)).await?;
        }
    }
    async fn request(
        &mut self,
        workspace: &Workspace,
        method: &str,
        params: &Value,
    ) -> Result<Value, Value> {
        match method {
            "initialize" if !self.initialized && params["protocolVersion"].is_string() => {
                self.initialized = true;
                self.elicitation = params["capabilities"]["elicitation"].is_object();
                Ok(protocol::initialize())
            }
            "ping" => Ok(serde_json::json!({})),
            "tools/list" if self.ready => Ok(Tool::list()),
            "tools/call" if self.ready => {
                let tool =
                    Tool::parse(params).map_err(|_| error(-32602, "Invalid tool or arguments"))?;
                Ok(protocol::tool_result(self.call(workspace, tool).await))
            }
            _ => Err(error(-32601, "Method not found or not initialized")),
        }
    }
    async fn call(&mut self, workspace: &Workspace, tool: Tool) -> Result<Value> {
        match tool {
            Tool::Restart {
                resource,
                request_id,
            } => {
                workspace
                    .restart(resource, request_id, async |plan| {
                        self.confirm(workspace.id(), plan).await
                    })
                    .await
            }
            Tool::Logs { resource, limit } => workspace.reads().await?.logs(&resource, limit).await,
            Tool::Operations { operation_id } => {
                workspace.reads().await?.operations(operation_id).await
            }
            Tool::Dependencies { resource } => {
                workspace.reads().await?.dependencies(&resource).await
            }
            Tool::Status { resource } => workspace.reads().await?.status(resource).await,
        }
    }
    async fn confirm(&mut self, workspace: &str, plan: &Value) -> Result<()> {
        ensure!(self.elicitation, "client cannot confirm");
        let id = Uuid::new_v4().to_string();
        timeout(Duration::from_secs(90), async {
            self.send(protocol::prompt(&id, workspace, plan)).await?;
            let response = serde_json::from_slice(&frame(&mut self.io).await?)?;
            ensure!(protocol::approved(&response, &id), "not approved");
            Ok(())
        })
        .await?
    }
}
