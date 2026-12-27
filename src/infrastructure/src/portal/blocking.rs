use anyhow::Result;
use tokio::sync::Semaphore;

// Cancellation of the waiter must not free capacity while its worker is still running.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    static CAPACITY: Semaphore = Semaphore::const_new(8);
    let permit = CAPACITY.acquire().await?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await?
}
