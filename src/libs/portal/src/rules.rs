use crate::OperationStatus;
use anyhow::{Result, ensure};
use serde_json::Value;
use workspaces::Operation as Op;
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
pub fn active(status: &Value) -> bool {
    status.as_str().is_some_and(|s| {
        s.parse::<OperationStatus>()
            .is_ok_and(OperationStatus::active)
    })
}
fn operation(q: &Value) -> Option<Op> {
    q["action"].as_str()?.parse().ok()
}
pub fn high_risk(entry: &Value, q: &Value) -> bool {
    let count = ["resources", "names"]
        .iter()
        .filter_map(|k| q[*k].as_array())
        .map(Vec::len)
        .max()
        .unwrap_or(0);
    entry["criticality"] == crate::Risk::High.as_ref()
        || count > 1
        || (count == 0
            && q["resource"].as_str().is_none_or(str::is_empty)
            && operation(q).is_some_and(Op::is_stack))
        || operation(q) == Some(Op::ForceStop)
        || q["force"] == true
        || operation(q) == Some(Op::Action)
            && entry["actions"][q["task"].as_str().unwrap_or("")]["risk"]
                == crate::Risk::High.as_ref()
}
pub fn validate_request(entry: &Value, q: &Value, recent: bool) -> Result<()> {
    ensure!(
        matches!(
            operation(q),
            Some(
                Op::Start
                    | Op::Stop
                    | Op::Restart
                    | Op::ForceStop
                    | Op::Action
                    | Op::Profile
                    | Op::Switch
                    | Op::Bind
            )
        ),
        "invalid operation"
    );
    ensure!(
        !high_risk(entry, q) || recent && q["confirm"].is_string() && q["confirm"] == entry["name"],
        "type the workspace name and sign in again if necessary"
    );
    Ok(())
}
pub fn approval_required(e: &Value, q: &Value) -> bool {
    e["approval"] == true
        || operation(q) == Some(Op::Action)
            && e["actions"][q["task"].as_str().unwrap_or("")]["approval"] == true
        || e["approval"]
            .as_array()
            .is_some_and(|a| a.contains(&q["action"]) || a.contains(&Value::from("*")))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn critical_confirmation_requires_target_and_fresh_auth() {
        let e = json!({"name":"Live","criticality":"high","approval":["stop"]});
        let q = json!({"action":"stop","confirm":"Live"});
        assert!(approval_required(&e, &q));
        assert!(validate_request(&e, &q, true).is_ok());
        assert!(validate_request(&e, &q, false).is_err());
        assert!(validate_request(&e, &json!({"action":"stop","confirm":"Other"}), true).is_err());
        assert!(!valid_id("../admin"));
    }
}
