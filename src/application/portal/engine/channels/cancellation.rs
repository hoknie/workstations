use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

type Cancel = Box<dyn Fn() -> bool + Send>;
static ACTIVE: LazyLock<Mutex<HashMap<String, Cancel>>> = LazyLock::new(Default::default);

/// Keep cancellation scoped to one invocation, including dropped futures.
pub(in crate::portal) struct Cancellation(String);

impl Cancellation {
    pub(in crate::portal::engine) fn register(
        id: &str,
        cancel: impl Fn() -> bool + Send + 'static,
    ) -> Option<Self> {
        let mut active = ACTIVE.lock().unwrap();
        if active.contains_key(id) {
            return None;
        }
        active.insert(id.into(), Box::new(cancel));
        Some(Self(id.into()))
    }
    pub(crate) fn cancel(id: &str) -> bool {
        ACTIVE
            .lock()
            .unwrap()
            .get(id)
            .is_some_and(|cancel| cancel())
    }
}

impl Drop for Cancellation {
    fn drop(&mut self) {
        ACTIVE.lock().unwrap().remove(&self.0);
    }
}
