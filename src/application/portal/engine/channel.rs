use serde_json::Value;
use tokio::sync::oneshot;

pub(super) struct Request {
    pub(super) payload: Value,
    pub(super) result: oneshot::Sender<Value>,
}
