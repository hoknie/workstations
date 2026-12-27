use serde_json::Value;
use tokio::sync::oneshot;

pub(in crate::portal::engine) struct Request {
    pub(in crate::portal::engine) payload: Value,
    pub(in crate::portal::engine) result: oneshot::Sender<Value>,
}
