use super::super::{PortalError, queue::Queue};
use anyhow::{Result, ensure};
use portal_domain::OperationStatus;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct OperationScheduler {
    pub(in crate::portal) startup: super::startup::Startup,
    sequence: u64,
    queues: HashMap<String, Queue>,
    active: usize,
}
impl OperationScheduler {
    const PER_WORKSPACE: usize = 128;
    const TOTAL: usize = 1024;
    pub fn reserve(&mut self, workspace: &str, queue: bool) -> Result<u64> {
        ensure!(self.active < Self::TOTAL, PortalError::Busy);
        if let Some(current) = self.get(workspace) {
            ensure!(
                current.len() < Self::PER_WORKSPACE && (queue || !current.busy()),
                PortalError::Busy
            );
        }
        self.sequence = self.sequence.checked_add(1).ok_or(PortalError::Busy)?;
        Ok(self.sequence)
    }
    pub(in crate::portal) fn get(&self, workspace: &str) -> Option<&Queue> {
        self.queues.get(workspace)
    }
    pub(in crate::portal) fn queue_mut(&mut self, workspace: &str) -> &mut Queue {
        self.queues.get_mut(workspace).expect("active ticket")
    }
    pub fn set(&mut self, workspace: &str, order: u64, status: OperationStatus) {
        if !status.active() {
            self.startup.finish(workspace, order, status);
        }
        let queue = self.queues.entry(workspace.to_owned()).or_default();
        let before = queue.len();
        queue.set(order, status);
        self.active = self.active - before + queue.len();
        if queue.is_empty() {
            self.queues.remove(workspace);
        }
    }
    pub fn recover(&mut self, order: u64) {
        self.sequence = self.sequence.max(order);
        self.queues.clear();
        self.active = 0;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use OperationStatus::*;
    #[test]
    fn approval_cannot_preempt_running_work() {
        let mut scheduler = OperationScheduler::default();
        scheduler.set("a", 1, AwaitingApproval);
        scheduler.set("a", 2, Running);
        scheduler.set("a", 1, Pending);
        assert!(!scheduler.get("a").unwrap().ready(1));
        assert!(scheduler.reserve("a", false).is_err());
        assert!(scheduler.reserve("b", false).is_ok());
        scheduler.set("a", 2, Succeeded);
        assert!(scheduler.get("a").unwrap().ready(1));
    }
    #[tokio::test]
    async fn capacity_is_released_and_waiters_are_signalled() {
        let mut scheduler = OperationScheduler::default();
        for order in 1..=OperationScheduler::PER_WORKSPACE as u64 {
            scheduler.set("a", order, Pending);
        }
        assert!(scheduler.reserve("a", true).is_err());
        let mut signal = scheduler.get("a").unwrap().subscribe();
        scheduler.set("a", 1, Cancelled);
        signal.changed().await.unwrap();
        assert!(scheduler.get("a").unwrap().ready(2));
        assert!(scheduler.reserve("a", true).is_ok());
    }
    #[test]
    fn admission_does_not_scale_with_retained_history() {
        let mut scheduler = OperationScheduler::default();
        scheduler.recover(100_000);
        for index in 0..OperationScheduler::TOTAL {
            let workspace = format!("workspace-{index}");
            let order = scheduler.reserve(&workspace, false).unwrap();
            assert_eq!(order, 100_001 + index as u64);
            scheduler.set(&workspace, order, OperationStatus::Pending);
        }
        assert!(scheduler.reserve("overflow", true).is_err());
        scheduler.set("workspace-0", 100_001, OperationStatus::Failed);
        assert!(scheduler.reserve("available", false).is_ok());
    }
}
