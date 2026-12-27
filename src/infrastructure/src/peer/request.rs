use serde_json::{Value, json};
use workspaces::Operation;
#[derive(Clone, Copy)]
pub(super) struct PeerRequest<'a> {
    pub resource: &'a str,
    pub action: Operation,
    pub log_offset: u16,
}
impl PeerRequest<'_> {
    pub(super) fn payload(self, instance: &str) -> Value {
        json!({"resource":self.resource,"action":self.action,"instance":instance,"log_offset":self.log_offset})
    }
}
