use super::{Execution, step::Step};
use anyhow::{Result, ensure};
use infrastructure::progress;
use std::{
    collections::BTreeSet,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
};
use workspaces::Diagnostic;

const DEFAULT_PARALLELISM: usize = 8;

// Release successors on individual completions. Failed steps retain
// their outgoing edges so only their descendants remain blocked. The scope
// joins every active worker before cancellation cleanup can begin.
impl Execution<'_> {
    fn report_waits(
        &self,
        pending: &[(Step, BTreeSet<Step>)],
        failed: &BTreeSet<Step>,
        limit: usize,
    ) {
        use progress::{Wait, WaitKind};
        if !progress::tracks_waits() {
            return;
        }
        for &(step, ref deps) in pending {
            // During restart the stop step owns the row until it completes.
            if matches!(step, Step::Start(i) if deps.contains(&Step::Stop(i))) {
                continue;
            }
            let name = &self.plan.order[step.index()];
            let blocked = deps.iter().any(|d| failed.contains(d));
            let kind = if blocked {
                WaitKind::Blocked
            } else if deps.is_empty() {
                WaitKind::Slot
            } else if matches!(step, Step::Stop(_)) {
                WaitKind::Consumers
            } else {
                WaitKind::Dependencies
            };
            let resources = deps
                .iter()
                .filter(|d| !blocked || failed.contains(d))
                .map(|d| self.plan.order[d.index()].clone())
                .collect();
            progress::waiting(
                name,
                Wait {
                    kind,
                    resources,
                    limit: deps.is_empty().then_some(limit),
                },
            );
        }
    }

    pub(super) fn schedule<T: Send>(
        &self,
        mut pending: Vec<(Step, BTreeSet<Step>)>,
        limit: Option<std::num::NonZeroUsize>,
        execute: impl Fn(Step) -> Result<T> + Sync,
    ) -> Result<Vec<T>> {
        let max_active = limit.map_or(DEFAULT_PARALLELISM, std::num::NonZeroUsize::get);
        if pending.len() == 1 {
            return Ok(vec![execute(pending[0].0)?]);
        }
        let mut results = Vec::with_capacity(pending.len());
        let mut order = std::collections::BTreeMap::new();
        for (index, (step, _)) in pending.iter().enumerate() {
            order.insert(*step, index);
        }
        let execute = &execute;
        thread::scope(|scope| -> Result<()> {
            let (tx, rx) = mpsc::channel();
            let mut active = 0;
            let mut failure = None;
            let mut failed = BTreeSet::new();
            while !pending.is_empty() || active > 0 {
                while active < max_active {
                    progress::check()?;
                    let Some(index) = pending.iter().position(|(_, deps)| deps.is_empty()) else {
                        break;
                    };
                    let (step, _) = pending.remove(index);
                    let tx = tx.clone();
                    thread::Builder::new().spawn_scoped(
                        scope,
                        progress::inherit(move || {
                            let result = catch_unwind(AssertUnwindSafe(|| execute(step)))
                                .unwrap_or_else(|_| Err(Diagnostic::execution_failed().into()));
                            let _ = tx.send((step, result));
                        }),
                    )?;
                    active += 1;
                }
                self.report_waits(&pending, &failed, max_active);
                if active == 0
                    && let Some(error) = failure.take()
                {
                    return Err(error);
                }
                ensure!(active > 0, Diagnostic::execution_failed());
                let (step, result) = rx.recv()?;
                active -= 1;
                match result {
                    Ok(value) => results.push((order[&step], value)),
                    Err(error) => {
                        failed.insert(step);
                        failure.get_or_insert(error);
                        continue;
                    }
                }
                for (_, deps) in &mut pending {
                    deps.remove(&step);
                }
            }
            failure.map_or(Ok(()), Err)
        })?;
        results.sort_by_key(|(index, _)| *index);
        Ok(results.into_iter().map(|(_, result)| result).collect())
    }
}
