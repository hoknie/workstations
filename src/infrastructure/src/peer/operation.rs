use super::{request::PeerRequest, transport::fetch};
use crate::environment::ContextEnv;
use anyhow::{Result, ensure};
use serde_json::Value;
use workspaces::{Diagnostic, Operation, Resource};
impl ContextEnv<'_> {
    pub fn operate_peer(&self, r: &Resource, action: Operation, log_offset: u16) -> Result<Value> {
        let data = fetch(
            self,
            &r.placement.scope,
            Some(PeerRequest {
                resource: &r.name,
                action,
                log_offset,
            }),
        )?;
        if action == Operation::Logs {
            ensure!(
                data["output"].is_string() && data["has_more"].is_boolean(),
                Diagnostic::peer_unavailable()
            );
            Ok(
                serde_json::json!({"output":data["output"],"has_more":data["has_more"],"boundary":data["boundary"]}),
            )
        } else {
            ensure!(data["ok"] == true, Diagnostic::peer_unavailable());
            Ok(data)
        }
    }
}
