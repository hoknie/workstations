use super::{Session, event::Event, health_cache::Probe};
use infrastructure::progress;
use serde_json::{Value, json};
use std::{
    sync::{Mutex, mpsc},
    thread,
};
use workspaces::{Diagnostic, Health, ResourceState, text};

impl Session<'_> {
    pub(in crate::cases::workspaces) fn stream(
        &self,
        profile: &str,
        send: &dyn Fn(Value),
        portal: bool,
    ) -> Value {
        let mut status = self.status(profile, false, true);
        if self.station.preview {
            return status;
        }
        let hosts = self.hosts(&mut status);
        let count = hosts.len();
        let queue = Mutex::new(hosts.into_iter());
        let events = super::event_queue::EventQueue::new(count);
        thread::scope(|scope| {
            for _ in 0..count.min(8) {
                let queue = &queue;
                let tx = events.tx.clone();
                scope.spawn(progress::inherit(move || {
                    loop {
                        let Some(host) = queue.lock().unwrap().next() else {
                            break;
                        };
                        let event = host.observe(self);
                        drop(host);
                        if tx.send(event).is_err() {
                            break;
                        }
                    }
                }));
            }
            let mut rows = status["services"].take();
            self.consume(rows.as_array_mut().unwrap(), profile, events, &|rows| {
                let mut frame = status.clone();
                frame["services"] = Value::Array(rows.to_vec());
                if portal {
                    self.task_operations(&mut frame);
                }
                send(frame);
            });
            status["services"] = rows;
        });
        if portal {
            self.task_operations(&mut status);
        }
        status
    }

    pub(in crate::cases::workspaces) fn background_publication(
        &self,
        mut rows: Vec<Value>,
        send: &dyn Fn(&[Value]),
    ) -> Vec<Value> {
        let events = super::event_queue::EventQueue::new(1);
        events
            .tx
            .send(Event::Host(
                rows.clone().into_iter().enumerate().collect(),
                Default::default(),
            ))
            .unwrap();
        self.consume(&mut rows, &self.station.profile, events, send);
        rows
    }

    fn consume(
        &self,
        rows: &mut [Value],
        profile: &str,
        events: super::event_queue::EventQueue,
        send: &dyn Fn(&[Value]),
    ) {
        let super::event_queue::EventQueue {
            tx,
            rx,
            mut pending,
        } = events;
        Probe::prune();
        let (jobs, queue) = mpsc::channel::<(
            usize,
            &workspaces::Resource,
            Probe,
            std::sync::Arc<infrastructure::peer::PeerSnapshot>,
        )>();
        let queue = Mutex::new(queue);
        thread::scope(|scope| {
            let mut workers = 0;
            while pending > 0 {
                let Ok(event) = rx.recv() else { break };
                pending -= 1;
                match event {
                    Event::Host(batch, peers) => {
                        let local = self.with_peers(&peers);
                        for (index, mut row) in batch {
                            let r = self.env.ws.get(text(&row["name"])).unwrap();
                            if let Some(probe) = local.reserve_health(profile, r, &mut row) {
                                if workers < 8 {
                                    let tx = tx.clone();
                                    let queue = &queue;
                                    scope.spawn(progress::inherit(move || {
                                        loop {
                                            let Ok((i, r, probe, peers)) =
                                                queue.lock().unwrap().recv()
                                            else {
                                                break;
                                            };
                                            let result = self
                                                .with_peers(&peers)
                                                .runtime(r)
                                                .and_then(|rt| rt.check_health());
                                            probe.finish(
                                                result
                                                    .as_ref()
                                                    .map(|(_, h)| *h)
                                                    .unwrap_or(Health::Unchecked),
                                            );
                                            if tx.send(Event::Health(i, result)).is_err() {
                                                break;
                                            }
                                        }
                                    }));
                                    workers += 1;
                                }
                                jobs.send((index, r, probe, peers.clone())).unwrap();
                                pending += 1;
                            }
                            rows[index] = row;
                        }
                    }
                    Event::Health(index, result) => {
                        let row = &mut rows[index];
                        row.as_object_mut().unwrap().remove("health_pending");
                        let (state, health) = result.unwrap_or_else(|e| {
                            row["detail"] = json!(format!("{e:#}"));
                            row["diagnostic"] = json!(Diagnostic::from_error(&e));
                            (ResourceState::Unknown, Health::Unchecked)
                        });
                        row["state"] = json!(state);
                        row["health"] = json!(health);
                    }
                }
                self.dependencies(rows);
                if pending > 0 {
                    send(rows);
                }
            }
            drop(jobs);
        });
    }
}
