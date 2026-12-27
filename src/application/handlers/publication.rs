use super::App;
use std::{future::Future, pin::Pin};
pub(crate) type Reconcile =
    for<'a> fn(&'a App) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send + 'a>>;
