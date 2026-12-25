use serde_json::Value;
use std::{collections::VecDeque, sync::Arc};

use super::operation::Operation;

#[derive(Default)]
pub(super) struct State {
    pub(super) current: Option<Operation>,
    pub(super) logs: VecDeque<(Value, Arc<Vec<Value>>)>,
    pub(super) completed: Option<(Operation, Value)>,
}

impl State {
    pub(super) fn activity(&self) -> Value {
        Value::Array(
            self.logs
                .iter()
                .map(|(summary, _)| summary.clone())
                .collect(),
        )
    }
}
