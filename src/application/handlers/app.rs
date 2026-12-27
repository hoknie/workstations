use infrastructure::providers::application_state::ApplicationState;

use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone)]
pub(crate) struct App {
    pub reconcile: super::publication::Reconcile,
    pub publication: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
    pub live: crate::handlers::live::Hub,
    pub host: String,
    pub auth: String,
    pub station: Arc<Mutex<ApplicationState>>,
}
