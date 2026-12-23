use super::{context::Context, observer::CURRENT};

pub(super) struct ObserverGuard(pub(super) Option<Context>);
impl Drop for ObserverGuard {
    fn drop(&mut self) {
        CURRENT.replace(self.0.take());
    }
}
