use std::sync::{Arc, atomic::AtomicBool};

use serde_json::Value;

type Observer = Box<dyn Fn(&str, workspaces::Stage, Value) + Send>;
pub(super) struct Context {
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) emit: Observer,
}
