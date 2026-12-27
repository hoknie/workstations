use crate::OperationStatus;
use crate::{OperationRequest, WorkspacePolicy};
use anyhow::Result;
use serde_json::Value;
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
pub fn high_risk(entry: &Value, input: &Value) -> bool {
    OperationRequest::decode(input)
        .is_ok_and(|request| WorkspacePolicy::decode(entry, request.task).high_risk(&request))
}
pub fn validate_request(entry: &Value, input: &Value, recent: bool) -> Result<()> {
    let request = OperationRequest::decode(input)?;
    WorkspacePolicy::decode(entry, request.task).validate(&request, recent)
}
pub fn approval_required(entry: &Value, input: &Value) -> bool {
    input["action"]
        .as_str()
        .and_then(|action| action.parse().ok())
        .is_some_and(|action| {
            WorkspacePolicy::decode(entry, input["task"].as_str()).approval_required(action)
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn explicit_batch_controls_skip_confirmation_but_implicit_stops_require_it() {
        let entry = json!({"name":"Dev"});
        for targets in [json!([]), json!(["api", "web"])] {
            let request = json!({"action":"start","resources":targets});
            assert!(validate_request(&entry, &request, false).is_ok());
            let critical = json!({"name":"Live","criticality":"high"});
            assert!(validate_request(&critical, &request, true).is_err());
            for action in ["stop", "restart"] {
                let request = json!({"action":action,"resources":targets});
                assert_eq!(
                    validate_request(&entry, &request, false).is_ok(),
                    targets == json!(["api", "web"])
                );
                assert!(validate_request(&critical, &request, true).is_err());
            }
        }
    }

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
