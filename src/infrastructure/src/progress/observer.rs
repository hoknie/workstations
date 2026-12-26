use anyhow::{Result, ensure};
use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use workspaces::Stage;

use super::context::Context;
use serde_json::{Value, json};
use workspaces::Diagnostic;
thread_local! {
    pub(super) static CURRENT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

pub fn with<T>(
    cancel: Arc<AtomicBool>,
    emit: impl Fn(&str, Stage, Value) + Send + 'static,
    f: impl FnOnce() -> T,
) -> T {
    let _restore = super::observer_guard::ObserverGuard(CURRENT.replace(Some(Context {
        cancel,
        emit: Box::new(emit),
    })));
    f()
}

pub fn cleanup<T>(f: impl FnOnce() -> T) -> T {
    let _restore = super::cancellation_guard::CancellationGuard(
        CURRENT.with_borrow_mut(|ctx| ctx.as_mut().map(|c| std::mem::take(&mut c.cancel))),
    );
    f()
}

pub fn active() -> bool {
    CURRENT.with_borrow(Option::is_some)
}

pub fn cancelled() -> bool {
    CURRENT.with_borrow(|ctx| {
        ctx.as_ref()
            .is_some_and(|c| c.cancel.load(Ordering::Acquire))
    })
}

pub fn check() -> Result<()> {
    ensure!(!cancelled(), Diagnostic::operation_cancelled());
    Ok(())
}

pub fn log(resource: &str, line: &str) {
    notify(resource, Stage::Log, || {
        Value::String(line.chars().take(4096).collect())
    });
}

pub fn emit(resource: &str, stage: Stage, message: Diagnostic) {
    notify(resource, stage, || json!(message));
}

fn notify(resource: &str, stage: Stage, message: impl FnOnce() -> Value) {
    CURRENT.with_borrow(|ctx| {
        if let Some(c) = ctx {
            (c.emit)(resource, stage, message())
        }
    });
}
