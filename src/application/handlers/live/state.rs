use serde_json::Value;

use super::operation::Operation;

#[derive(Default)]
pub(super) struct State {
    pub(super) current: Option<Operation>,
    pub(super) completed: Option<(Operation, Value)>,
}
