use anyhow::{Context, Result};
use portal_domain::{OperationFailure, OperationResult, OperationStatus};
use serde_json::{Value, json};

/// Decode scheduler fields separately. Preserve additional history fields when updating a record.
pub(super) struct OperationRecord {
    pub status: OperationStatus,
    pub actor: String,
    pub revision: String,
    pub row: Value,
}
impl OperationRecord {
    pub fn decode(row: Value) -> Result<Self> {
        Ok(Self {
            status: row["status"].as_str().context("missing status")?.parse()?,
            actor: row["actor"].as_str().context("missing actor")?.to_owned(),
            revision: row["revision"]
                .as_str()
                .context("missing revision")?
                .to_owned(),
            row,
        })
    }
    pub fn complete(&mut self, result: OperationResult<Value>, now: i64) {
        self.status = result.status();
        self.row["status"] = json!(self.status);
        self.row["updated"] = json!(now);
        self.row["duration"] = json!(now - self.row["started"].as_i64().unwrap_or(now));
        match result {
            OperationResult::Succeeded(value) => {
                self.row["output"] = value["output"].clone();
                self.row["result"] = value;
            }
            OperationResult::Failed(failure) if failure != OperationFailure::OutcomeUnknown => {
                self.row["error"] = json!("Workspace operation failed");
            }
            _ => {}
        }
    }
}
