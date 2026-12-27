use super::WaitKind;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Wait {
    pub kind: WaitKind,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}
