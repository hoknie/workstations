use super::observer::CURRENT;
use std::sync::{Arc, atomic::AtomicBool};

pub(super) struct CancellationGuard(pub(super) Option<Arc<AtomicBool>>);
impl Drop for CancellationGuard {
    fn drop(&mut self) {
        CURRENT.with_borrow_mut(|ctx| {
            if let (Some(ctx), Some(flag)) = (ctx, self.0.take()) {
                ctx.cancel = flag;
            }
        });
    }
}
