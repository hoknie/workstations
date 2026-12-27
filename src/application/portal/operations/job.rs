pub(super) struct Job {
    pub key: String,
    pub workspace: String,
    pub order: u64,
    pub created: i64,
    pub token: String,
    pub command: serde_json::Value,
}
