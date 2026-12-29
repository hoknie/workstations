use super::{directory, local};
use anyhow::Result;
use serde_json::Value;
pub(in crate::portal) async fn impact(entry: Value, resource: String) -> Result<Value> {
    infrastructure::portal::blocking(move || {
        directory::describe_target(&local::load(&entry)?, Some(resource))
    })
    .await
}
