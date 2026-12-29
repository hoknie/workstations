use infrastructure::{peer::PeerSnapshot, runtime::DockerSnapshot};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, OnceLock, Weak},
};

// Share only overlapping observations. Rebuild rows and permissions per request.
static ACTIVE: LazyLock<Mutex<HashMap<[u8; 32], Weak<Flight>>>> = LazyLock::new(Default::default);
pub(super) struct Flight {
    pub id: String,
    complete: AtomicBool,
    pub docker: DockerSnapshot,
    pub peer: OnceLock<PeerSnapshot>,
}
impl Flight {
    pub fn retire(&self) {
        self.complete.store(true, Ordering::Release);
    }
    pub fn acquire(key: [u8; 32]) -> Arc<Self> {
        let mut active = ACTIVE.lock().unwrap();
        active.retain(|_, v| v.strong_count() > 0);
        if let Some(current) = active.get(&key).and_then(Weak::upgrade)
            && !current.complete.load(Ordering::Acquire)
        {
            return current;
        }
        let entry = Arc::new(Self {
            complete: AtomicBool::new(false),
            id: uuid::Uuid::new_v4().to_string(),
            docker: Default::default(),
            peer: Default::default(),
        });
        active.insert(key, Arc::downgrade(&entry));
        entry
    }
}
