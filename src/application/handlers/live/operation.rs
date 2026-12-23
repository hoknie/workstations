use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, atomic::AtomicBool},
};

pub(super) struct Operation {
    pub(super) id: String,
    pub(super) start: Value,
    pub(super) history: VecDeque<Value>,
    pub(super) prior: BTreeMap<String, Value>,
    pub(super) cancel: Arc<AtomicBool>,
}

impl Operation {
    pub(super) fn snapshot(&self) -> Value {
        let mut state = self.start.clone();
        let previous = self
            .prior
            .values()
            .chain(self.history.iter())
            .collect::<Vec<_>>();
        state["events"] = json!(previous);
        state
    }
}
