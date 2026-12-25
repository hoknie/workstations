use serde_json::Value;
use std::sync::{Arc, atomic::AtomicBool};

pub(super) struct Operation {
    pub(super) id: String,
    pub(super) start: Value,
    pub(super) history: Vec<Value>,
    pub(super) cancel: Arc<AtomicBool>,
}

impl Operation {
    pub(super) fn snapshot(&self) -> Value {
        let mut state = self.start.clone();
        state["events"] = Value::Array(self.history.clone());
        state
    }
}
