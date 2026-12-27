use serde_json::Value;
use workspaces::Operation;
pub enum ApprovalPolicy {
    Always,
    Selected(Vec<Operation>),
}
impl ApprovalPolicy {
    pub fn decode(value: &Value) -> Self {
        let list = value.as_array().map(Vec::as_slice).unwrap_or_default();
        if value == true || list.iter().any(|v| v == "*") {
            return Self::Always;
        }
        Self::Selected(
            list.iter()
                .filter_map(|v| v.as_str()?.parse().ok())
                .collect(),
        )
    }
    pub fn requires(&self, action: Operation) -> bool {
        match self {
            Self::Always => true,
            Self::Selected(operations) => operations.contains(&action),
        }
    }
}
