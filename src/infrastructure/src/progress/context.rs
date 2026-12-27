use std::sync::{Arc, atomic::AtomicBool};

use serde_json::Value;

type Observer = Arc<dyn Fn(&str, workspaces::Stage, Value) + Send + Sync>;
type WaitObserver = Arc<dyn Fn(&str, super::Wait) + Send + Sync>;
type CleanupFilter = Arc<dyn Fn(&str) -> bool + Send + Sync>;
#[derive(Clone)]
pub(super) struct Context {
    pub(super) wait: Option<WaitObserver>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) cleanup: Option<CleanupFilter>,
    pub(super) emit: Observer,
}
