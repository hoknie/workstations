use serde_json::Value;
use std::collections::VecDeque;

use super::operation::Operation;

#[derive(Default)]
pub(super) struct State {
    pub(super) current: Option<Operation>,
    pub(super) earlier: VecDeque<(String, Vec<Value>)>,
    pub(super) completed: Option<(Operation, Value)>,
}
