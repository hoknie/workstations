use std::sync::Arc;
use tokio::sync::{Mutex, Notify, broadcast};
#[derive(Clone)]
pub(crate) struct Lifecycle {
    pub started: i64,
    pub events: broadcast::Sender<()>,
    pub edit: Arc<Mutex<()>>,
    pub shutdown: Arc<Notify>,
}
