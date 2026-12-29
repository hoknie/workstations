use super::event::Event;
use std::sync::mpsc::{self, Receiver, Sender};
pub(super) struct EventQueue {
    pub tx: Sender<Event>,
    pub rx: Receiver<Event>,
    pub pending: usize,
}
impl EventQueue {
    pub fn new(pending: usize) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, pending }
    }
}
