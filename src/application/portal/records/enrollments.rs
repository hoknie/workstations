use super::super::Portal;
use anyhow::Result;
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
pub(crate) async fn pending(p: &Portal) -> Result<Value> {
    let mut tickets = p.db.list(RecordKind::Enrollment).await?;
    tickets.sort_by_key(|r| std::cmp::Reverse(r["expires"].as_i64()));
    Ok(Value::Array(
        tickets
            .into_iter()
            .map(|r| {
                json!({
                    "id":r["id"], "name":r["workspace"]["name"], "expires":r["expires"]
                })
            })
            .collect(),
    ))
}
