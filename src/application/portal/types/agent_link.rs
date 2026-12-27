use anyhow::Result;
use std::sync::{Arc, atomic::AtomicBool};
use tokio::task::JoinHandle;
pub(crate) struct AgentLink {
    pub(in crate::portal) url: String,
    pub(in crate::portal) online: Arc<AtomicBool>,
    pub(in crate::portal) task: Option<JoinHandle<Result<()>>>,
}

impl Drop for AgentLink {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}
