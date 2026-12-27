use crate::portal::scheduling::batch::Selection;
use portal_domain::OperationStatus;
use std::collections::BTreeMap;
use std::collections::HashSet;
use tokio::sync::watch;

// Only live tickets are kept here. Approval retains the original submission order.
#[derive(Default)]
pub(in crate::portal) struct Queue {
    parallel: BTreeMap<u64, Selection>,
    tickets: BTreeMap<u64, OperationStatus>,
    changed: watch::Sender<()>,
}
impl Queue {
    pub fn busy(&self) -> bool {
        self.tickets
            .values()
            .any(|status| *status != OperationStatus::AwaitingApproval)
    }
    pub fn contains(&self, order: u64) -> bool {
        self.tickets.contains_key(&order)
    }
    pub fn is_empty(&self) -> bool {
        self.tickets.is_empty()
    }
    pub fn len(&self) -> usize {
        self.tickets.len()
    }
    pub fn set(&mut self, order: u64, status: OperationStatus) {
        if status.active() {
            self.tickets.insert(order, status);
        } else {
            self.parallel.remove(&order);
            self.tickets.remove(&order);
        }
        self.changed.send_replace(());
    }
    pub fn available(&self, names: &HashSet<String>) -> bool {
        self.parallel
            .values()
            .all(|(_, other)| names.is_disjoint(other))
    }
    pub fn attach(&mut self, order: u64, selection: Selection) {
        self.parallel.insert(order, selection);
    }
    pub fn batch(&self, order: u64) -> Option<Selection> {
        self.parallel.get(&order).cloned()
    }
    pub fn ready(&self, order: u64) -> bool {
        if self.parallel.contains_key(&order) {
            return self.tickets.get(&order) == Some(&OperationStatus::Pending);
        }
        self.parallel.is_empty()
            && !self
                .tickets
                .values()
                .any(|status| *status == OperationStatus::Running)
            && self
                .tickets
                .iter()
                .find(|(_, status)| **status == OperationStatus::Pending)
                .is_some_and(|(first, _)| *first == order)
    }
    pub fn subscribe(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }
}
